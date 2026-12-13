//! Terminal cell grid, the rasterizer for turtle segments, and the falling leaves.

use std::f64::consts::TAU;
use std::io::{self, Write};

use clap::ValueEnum;
use crossterm::cursor::MoveTo;
use crossterm::queue;
use crossterm::style::{Color, Print, ResetColor, SetForegroundColor};
use crossterm::terminal::{Clear, ClearType};

use crate::clouds::Clouds;
use crate::lsystem::{LSystem, PLANTS, Segment};
use crate::palette::FallPalette;
use crate::sun::Sun;

/// Character set for branches and leaves
#[derive(Clone, Copy, PartialEq, ValueEnum)]
pub enum Glyphs {
    /// `| / \ _` by branch direction, `.,'` for leaves in the air
    Ascii,
    /// Braille dots (2x4 per cell) for branches, Nerd Font leaf icons in the air
    Nerd,
}

impl Glyphs {
    /// Shortest drawn step, in columns
    fn min_step(self) -> f64 {
        match self {
            Glyphs::Ascii => 0.9,
            Glyphs::Nerd => 0.6,
        }
    }

    /// Raster samples per column of segment length
    fn samples_per_col(self) -> f64 {
        match self {
            Glyphs::Ascii => 3.0,
            Glyphs::Nerd => 8.0,
        }
    }

    /// Leaves in the air
    fn falling(self) -> &'static [char] {
        match self {
            Glyphs::Ascii => &['.', ',', '\'', '`'],
            // nf-md-leaf_maple, nf-md-leaf, nf-fa-leaf
            Glyphs::Nerd => &['\u{F0C93}', '\u{F032A}', '\u{F06C}'],
        }
    }

    /// Leaves on the bottom row
    fn ground(self) -> &'static [char] {
        match self {
            Glyphs::Ascii => &['.', ',', '_'],
            Glyphs::Nerd => &['⣀', '⡀', '⢀', '⣀', '\u{F0C93}'],
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub struct Cell {
    pub glyph: char,
    pub color: Color,
}

/// Cells on screen after a write, the baseline for `write_changes`
pub struct Frame(Vec<Option<Cell>>);

/// Terminal cell grid. A cell is about twice as tall as it is wide, so one world unit spans
/// half as many rows as columns.
pub struct Canvas {
    cols: usize,
    rows: usize,
    glyphs: Glyphs,
    /// Width of an earlier draw to keep the layout of, see `keep_layout`
    kept_cols: Option<usize>,
    /// Columns that `draw` and the animation fill, `cols` or the kept layout width
    width: usize,
    /// Trees and ground leaves, row-major, `None` for blank cells
    cells: Vec<Option<Cell>>,
    /// Sun behind the trees, drawn on blank cells
    sun: Option<Sun>,
    /// Clouds behind the sun and trees
    clouds: Option<Clouds>,
    /// Leaves in the air, drawn over blank cells and the sun
    fall: Option<Fall>,
    /// Seconds of animation since `draw`
    time: f64,
    /// Indices of tree foliage and ground leaf cells, lit where a ray crosses them
    leaf_cells: Vec<usize>,
}

/// Bounding box of a set of segments, world units
struct Extent {
    min_x: f64,
    max_x: f64,
    min_y: f64,
    max_y: f64,
}

impl Extent {
    fn of(segments: &[Segment]) -> Extent {
        let mut e = Extent { min_x: f64::INFINITY, max_x: f64::NEG_INFINITY, min_y: f64::INFINITY, max_y: f64::NEG_INFINITY };
        for s in segments {
            e.min_x = e.min_x.min(s.x0).min(s.x1);
            e.max_x = e.max_x.max(s.x0).max(s.x1);
            e.min_y = e.min_y.min(s.y0).min(s.y1);
            e.max_y = e.max_y.max(s.y0).max(s.y1);
        }
        e
    }

    fn width(&self) -> f64 {
        (self.max_x - self.min_x).max(1e-9)
    }

    fn height(&self) -> f64 {
        (self.max_y - self.min_y).max(1e-9)
    }

    /// Columns per unit step that fit `max_width` columns by `height` rows
    fn scale(&self, max_width: f64, height: f64) -> f64 {
        (max_width / self.width()).min(2.0 * height / self.height())
    }
}

/// One plant in the scene, standing on the bottom row
struct Tree {
    segments: Vec<Segment>,
    extent: Extent,
    /// Columns per unit step
    scale: f64,
    /// Plant width, columns
    width: f64,
    /// Plant height, rows
    height: f64,
    /// Left edge, a whole column
    left: f64,
    /// Row for world y = extent.max_y
    y_top: f64,
    /// Color brightness, below 1 for trees behind the front one
    shade: f64,
}

impl Tree {
    /// Brightness of a back tree as (base, per unit of height share, noise half-range), so
    /// shorter trees farther back are darker
    const BACK_SHADE: (f64, f64, f64) = (0.6, 0.3, 0.05);

    /// `lsystem` grown to `height` rows and at most `max_width` columns, base on the second to
    /// last row of a `rows` tall canvas
    fn grow(lsystem: &LSystem, max_width: f64, height: f64, rows: usize, min_step: f64, shade: f64) -> Tree {
        let segments = lsystem.grow(|segments| Extent::of(segments).scale(max_width, height) >= min_step);
        let extent = Extent::of(&segments);
        let scale = extent.scale(max_width, height);
        Tree {
            width: extent.width() * scale,
            height: extent.height() * scale / 2.0,
            y_top: rows as f64 - 1.5 - extent.height() * scale / 2.0,
            left: 0.0,
            scale,
            shade,
            extent,
            segments,
        }
    }

    /// (column, row) for a world point
    fn to_cell(&self, x: f64, y: f64) -> (f64, f64) {
        (self.left + (x - self.extent.min_x) * self.scale, self.y_top + (self.extent.max_y - y) * self.scale / 2.0)
    }
}

/// Trees in a row across the canvas, neighbors overlapping
struct Scene {
    /// Draw order, back to front
    trees: Vec<Tree>,
}

impl Scene {
    const MAX_TREES: usize = 4;
    /// Horizontal overlap of neighbors, fraction of the narrower width
    const OVERLAP: f64 = 0.3;

    /// As many trees as fit in `cols` columns, up to MAX_TREES. The full-height front tree is
    /// in the middle, shorter trees behind it on both sides. `plant` fixes the L-system for
    /// all trees, otherwise each one is random.
    fn plant(cols: usize, rows: usize, glyphs: Glyphs, plant: Option<&'static LSystem>, rng: &mut fastrand::Rng) -> Scene {
        let (max_width, height) = ((cols - 2) as f64, (rows - 2) as f64);
        let mut trees: Vec<Tree> = (0..Self::MAX_TREES)
            .map(|i| {
                let lsystem = plant.unwrap_or_else(|| &PLANTS[rng.usize(..PLANTS.len())]);
                let (base, per_share, noise) = Tree::BACK_SHADE;
                let share = if i == 0 { 1.0 } else { 0.55 + 0.4 * rng.f64() };
                let shade = if i == 0 { 1.0 } else { base + per_share * share + noise * (2.0 * rng.f64() - 1.0) };
                Tree::grow(lsystem, max_width, height * share, rows, glyphs.min_step(), shade)
            })
            .collect();
        // Drop back trees until the row fits, the front tree always stays
        let mut order = Self::order(trees.len());
        while order.len() > 1 && Self::row_width(&trees, &order) > max_width {
            order = Self::order(order.len() - 1);
        }
        let mut x = (cols as f64 - Self::row_width(&trees, &order)) / 2.0;
        for (pos, &i) in order.iter().enumerate() {
            trees[i].left = x.floor();
            if let Some(&next) = order.get(pos + 1) {
                x += Self::step(&trees[i], &trees[next]);
            }
        }
        trees.truncate(order.len());
        // Back trees shortest first, then the front tree
        let front = trees.remove(0);
        trees.sort_by(|a, b| a.height.total_cmp(&b.height));
        trees.push(front);
        Scene { trees }
    }

    /// Left-to-right tree indices for `count` trees, front tree (index 0) in the middle
    fn order(count: usize) -> Vec<usize> {
        let mid = count / 2;
        (1..=mid).chain([0]).chain(mid + 1..count).collect()
    }

    /// Left edge of `b` relative to `a` when `b` stands right of `a`
    fn step(a: &Tree, b: &Tree) -> f64 {
        a.width - Self::OVERLAP * a.width.min(b.width)
    }

    fn row_width(trees: &[Tree], order: &[usize]) -> f64 {
        let steps: f64 = order.windows(2).map(|pair| Self::step(&trees[pair[0]], &trees[pair[1]])).sum();
        steps + order.last().map_or(0.0, |&i| trees[i].width)
    }
}

/// Per-cell raster state for all trees in a scene
struct Raster {
    /// Braille dot bits
    dots: Vec<u8>,
    /// Shade of the tree with a leaf in each cell, where falling leaves start
    leaves: Vec<Option<f64>>,
    /// Id of the last tree drawn into each cell, 0 for none
    owner: Vec<usize>,
}

impl Raster {
    fn new(len: usize) -> Self {
        Raster { dots: vec![0; len], leaves: vec![None; len], owner: vec![0; len] }
    }

    /// Hands a cell to tree `id`. Dots from trees behind it are cleared, so the front tree
    /// covers them instead of mixing into one braille glyph.
    fn claim(&mut self, idx: usize, id: usize) {
        if self.owner[idx] != id {
            self.owner[idx] = id;
            self.dots[idx] = 0;
            self.leaves[idx] = None;
        }
    }
}

/// Leaf in the air
struct FallingLeaf {
    glyph: char,
    color: Color,
    /// Sway center column
    col: f64,
    row: f64,
    /// Fall speed, rows/s
    speed: f64,
    /// Sideways speed, columns/s. Proportional to `speed`, so leaves from one branch spread
    /// in a cone below it.
    drift: f64,
    /// Wind speed factor for this leaf
    catch: f64,
    /// Sway amplitude, columns
    sway: f64,
    /// Sway angular frequency, rad/s
    omega: f64,
    phase: f64,
    /// Seconds since leaving the branch
    age: f64,
}

impl FallingLeaf {
    /// (column, row) of the cell under the leaf
    fn cell(&self) -> (isize, isize) {
        let col = self.col + self.sway * (self.omega * self.age + self.phase).sin();
        (col.floor() as isize, self.row.floor() as isize)
    }

    /// Moves the leaf `dt` seconds along its fall, with `wind` in columns/s
    fn advance(&mut self, dt: f64, wind: f64) {
        self.age += dt;
        self.row += self.speed * dt;
        self.col += (self.drift + self.catch * wind) * dt;
    }
}

/// Gusts that push all leaves sideways
struct Wind {
    /// Seconds since the start of the fall
    time: f64,
    /// Start time of the next gust, s
    next: f64,
    /// Current gust as (start s, duration s, peak columns/s, signed)
    gust: Option<(f64, f64, f64)>,
}

impl Wind {
    /// Calm range between gusts, s
    const CALM: (f64, f64) = (3.0, 8.0);
    /// Gust duration range, s
    const DURATION: (f64, f64) = (1.5, 4.0);
    /// Gust peak speed range, columns/s
    const PEAK: (f64, f64) = (1.5, 4.0);

    fn new(rng: &mut fastrand::Rng) -> Wind {
        Wind { time: 0.0, next: Fall::between(rng, (1.0, 4.0)), gust: None }
    }

    /// Wind speed now, columns/s. A gust rises and falls as sin^2 over its duration.
    fn speed(&self) -> f64 {
        self.gust.map_or(0.0, |(start, duration, peak)| {
            peak * (std::f64::consts::PI * (self.time - start) / duration).sin().powi(2)
        })
    }

    fn tick(&mut self, dt: f64, rng: &mut fastrand::Rng) {
        self.time += dt;
        if let Some((start, duration, _)) = self.gust
            && self.time >= start + duration
        {
            self.gust = None;
            self.next = self.time + Fall::between(rng, Self::CALM);
        }
        if self.gust.is_none() && self.time >= self.next {
            let sign = if rng.bool() { 1.0 } else { -1.0 };
            self.gust = Some((self.time, Fall::between(rng, Self::DURATION), sign * Fall::between(rng, Self::PEAK)));
        }
    }
}

/// Leaves falling from the canopies down to the row above the ground
struct Fall {
    leaves: Vec<FallingLeaf>,
    /// Canopy leaf cells (column, row, tree shade), where each leaf starts
    sources: Vec<(usize, usize, f64)>,
    cols: usize,
    /// Bottom row, where a leaf starts over
    ground: usize,
    wind: Wind,
    glyphs: &'static [char],
    palette: FallPalette,
    rng: fastrand::Rng,
}

impl Fall {
    /// Brightness of a falling leaf relative to its tree. A leaf icon fills more of its cell
    /// than the sparse braille dots of the foliage, so the same color reads more opaque.
    const ICON_DIM: f64 = 0.75;
    /// Fall speed range, rows/s. Log-uniform, so each doubling of speed is equally likely.
    const SPEED: (f64, f64) = (0.3, 1.6);
    /// Half-angle of the cone below a branch, columns of drift per row fallen
    const SPREAD: f64 = 0.7;
    /// Wind pickup range, fraction of the wind speed
    const CATCH: (f64, f64) = (0.5, 1.2);
    /// Sway amplitude range, columns
    const SWAY: (f64, f64) = (0.2, 0.6);
    /// Sway period range, s
    const PERIOD: (f64, f64) = (2.0, 5.0);

    fn between(rng: &mut fastrand::Rng, (lo, hi): (f64, f64)) -> f64 {
        lo + (hi - lo) * rng.f64()
    }

    /// Leaf leaving a random canopy cell, shaded like its tree
    fn spawn(&mut self) -> FallingLeaf {
        let (col, row, shade) = self.sources[self.rng.usize(..self.sources.len())];
        let rng = &mut self.rng;
        let (slow, fast) = Self::SPEED;
        let speed = slow * (fast / slow).powf(rng.f64());
        FallingLeaf {
            speed,
            drift: speed * Self::between(rng, (-Self::SPREAD, Self::SPREAD)),
            catch: Self::between(rng, Self::CATCH),
            sway: Self::between(rng, Self::SWAY),
            omega: TAU / Self::between(rng, Self::PERIOD),
            phase: Self::between(rng, (0.0, TAU)),
            glyph: rng.choice(self.glyphs).copied().unwrap_or('.'),
            color: FallPalette::shade(self.palette.leaf(col as isize, row as isize), shade * Self::ICON_DIM),
            col: col as f64 + 0.5,
            row: row as f64 + 0.5,
            age: 0.0,
        }
    }

    /// Advances wind and leaves by `dt` seconds. A leaf that reaches the ground or leaves the
    /// canvas starts over from a canopy cell.
    fn tick(&mut self, dt: f64) {
        self.wind.tick(dt, &mut self.rng);
        let wind = self.wind.speed();
        for i in 0..self.leaves.len() {
            self.leaves[i].advance(dt, wind);
            let (col, _) = self.leaves[i].cell();
            if self.leaves[i].row >= self.ground as f64 || col < 0 || col >= self.cols as isize {
                self.leaves[i] = self.spawn();
            }
        }
    }
}

impl Canvas {
    /// Glyph by visual branch heading (degrees mod 180)
    const BRANCH_GLYPHS: [(f64, char); 5] = [(22.5, '_'), (67.5, '/'), (112.5, '|'), (157.5, '\\'), (180.0, '_')];
    /// Braille dot bits by (row, column) within a cell (Unicode 0x2800 block layout)
    const BRAILLE_BITS: [[u8; 2]; 4] = [[0x01, 0x08], [0x02, 0x10], [0x04, 0x20], [0x40, 0x80]];
    /// Growth in columns up to which `keep_layout` applies
    const KEEP_LAYOUT_GROWTH: usize = 2;

    pub fn new(cols: usize, rows: usize, glyphs: Glyphs) -> Canvas {
        let cells = vec![None; cols * rows];
        Canvas { cols, rows, glyphs, kept_cols: None, width: cols, cells, sun: None, clouds: None, fall: None, time: 0.0, leaf_cells: Vec::new() }
    }

    /// Lays out the scene for a `cols` wide canvas when this canvas is at most
    /// KEEP_LAYOUT_GROWTH columns wider. A pane that grows by a column after a draw then
    /// redraws the same frame.
    pub fn keep_layout(&mut self, cols: usize) {
        self.kept_cols = Some(cols);
    }

    fn layout_cols(&self) -> usize {
        match self.kept_cols {
            Some(cols) if cols >= 4 && cols <= self.cols && self.cols - cols <= Self::KEEP_LAYOUT_GROWTH => cols,
            _ => self.cols,
        }
    }

    fn index(&self, col: isize, row: isize) -> Option<usize> {
        let (col, row) = (usize::try_from(col).ok()?, usize::try_from(row).ok()?);
        (row < self.rows && col < self.width).then_some(row * self.cols + col)
    }

    fn branch_glyph(dx: f64, dy: f64) -> char {
        let angle = dy.atan2(dx).to_degrees().rem_euclid(180.0);
        Self::BRANCH_GLYPHS.iter().find(|(limit, _)| angle < *limit).map_or('_', |(_, glyph)| *glyph)
    }

    /// Braille bit for a point at fractional cell position (col, row)
    fn braille_bit(col: f64, row: f64) -> u8 {
        let dot_col = ((col - col.floor()) * 2.0) as usize;
        let dot_row = ((row - row.floor()) * 4.0) as usize;
        Self::BRAILLE_BITS[dot_row.min(3)][dot_col.min(1)]
    }

    /// Draws the scene. `plant` fixes the L-system for all trees, otherwise each is random.
    pub fn draw(&mut self, plant: Option<&'static LSystem>, seed: u64) {
        if self.cols < 4 || self.rows < 4 {
            return;
        }
        // Everything below stays inside `width`, so a canvas wider than a kept layout draws
        // the same cells and leaves the extra columns blank
        self.width = self.layout_cols();
        let mut rng = fastrand::Rng::with_seed(seed);
        let palette = FallPalette::new(&mut rng);
        let mut raster = Raster::new(self.cells.len());
        let scene = Scene::plant(self.width, self.rows, self.glyphs, plant, &mut rng);
        for (i, tree) in scene.trees.iter().enumerate() {
            self.draw_tree(tree, i + 1, &palette, &mut raster);
        }
        if self.glyphs == Glyphs::Nerd {
            for (cell, bits) in self.cells.iter_mut().zip(&raster.dots) {
                if let Some(cell) = cell {
                    cell.glyph = char::from_u32(0x2800 + u32::from(*bits)).unwrap_or(' ');
                }
            }
        }
        self.place_sun(&mut rng);
        self.clouds = Some(Clouds::new(rng.u64(..), self.glyphs, (self.cols, self.width, self.rows)));
        self.leaf_cells = (0..raster.leaves.len()).filter(|&i| raster.leaves[i].is_some()).collect();
        self.scatter_leaves(&raster.leaves, palette, rng);
    }

    fn draw_tree(&mut self, tree: &Tree, id: usize, palette: &FallPalette, raster: &mut Raster) {
        let max_depth = tree.segments.iter().map(|s| s.depth).max().unwrap_or(0).max(1) as f64;
        // Leaf cells of this tree only, so its bark covers leaves of trees behind it
        let mut tips = vec![false; self.cells.len()];
        for seg in &tree.segments {
            let (c0, r0) = tree.to_cell(seg.x0, seg.y0);
            let (c1, r1) = tree.to_cell(seg.x1, seg.y1);
            let glyph = Self::branch_glyph(c1 - c0, 2.0 * (r0 - r1));
            let length = (c1 - c0).hypot(2.0 * (r1 - r0));
            let steps = ((length * self.glyphs.samples_per_col()) as usize).max(1);
            // Trunk two braille dots wide, one dot = 0.5 columns
            let width = if self.glyphs == Glyphs::Nerd && seg.depth == 0 { 2 } else { 1 };
            for i in 0..=steps {
                let t = i as f64 / steps as f64;
                for dot in 0..width {
                    let (c, r) = (c0 + (c1 - c0) * t + 0.5 * dot as f64, r0 + (r1 - r0) * t);
                    let (col, row) = (c.floor() as isize, r.floor() as isize);
                    let Some(idx) = self.index(col, row) else { continue };
                    raster.claim(idx, id);
                    raster.dots[idx] |= Self::braille_bit(c, r);
                    if seg.tip {
                        tips[idx] = true;
                        raster.leaves[idx] = Some(tree.shade);
                        let color = FallPalette::shade(palette.leaf(col, row), tree.shade);
                        self.cells[idx] = Some(Cell { glyph, color });
                    } else if !tips[idx] {
                        let color = FallPalette::shade(palette.bark(seg.depth as f64 / max_depth), tree.shade);
                        self.cells[idx] = Some(Cell { glyph, color });
                    }
                }
            }
        }
    }

    /// Leaves on the bottom row, and leaves in the air below the canopies
    fn scatter_leaves(&mut self, leaves: &[Option<f64>], palette: FallPalette, mut rng: fastrand::Rng) {
        let sources: Vec<(usize, usize, f64)> = (0..leaves.len())
            .filter_map(|i| leaves[i].map(|shade| (i % self.cols, i / self.cols, shade)))
            .collect();
        if sources.is_empty() {
            return;
        }
        let ground = self.rows - 1;
        let left = sources.iter().map(|&(col, _, _)| col).min().unwrap_or(0).saturating_sub(4);
        let right = (sources.iter().map(|&(col, _, _)| col).max().unwrap_or(0) + 4).min(self.width - 1);
        for col in left..=right {
            if rng.f64() < 0.3 {
                let glyph = rng.choice(self.glyphs.ground()).copied().unwrap_or('.');
                let idx = ground * self.cols + col;
                if self.cells[idx].is_none() {
                    self.cells[idx] = Some(Cell { glyph, color: palette.leaf(col as isize, ground as isize) });
                    self.leaf_cells.push(idx);
                }
            }
        }
        // At least 6 leaves in the air, each part way down its cone and over a blank cell
        let target = (sources.len() / 20).max(6);
        let wind = Wind::new(&mut rng);
        let mut fall = Fall { leaves: Vec::new(), sources, cols: self.width, ground, wind, glyphs: self.glyphs.falling(), palette, rng };
        for _ in 0..target * 20 {
            if fall.leaves.len() == target {
                break;
            }
            let mut leaf = fall.spawn();
            let drop = fall.rng.f64() * (ground as f64 - leaf.row);
            leaf.advance(drop / leaf.speed, 0.0);
            let (col, row) = leaf.cell();
            if (row as usize) < ground && self.index(col, row).is_some_and(|idx| self.cells[idx].is_none()) {
                fall.leaves.push(leaf);
            }
        }
        self.fall = Some(fall);
    }

    /// Sun in the upper corner with fewer tree cells, behind the trees. Rays may run off the
    /// canvas edges.
    fn place_sun(&mut self, rng: &mut fastrand::Rng) {
        let radius = Sun::radius_for(self.rows);
        let cols = self.width as f64;
        let row = (self.rows as f64 * 0.2).max(radius / 2.0 + 2.0);
        let covered = |center: f64| {
            let span = (center - radius).max(0.0) as usize..((center + radius) as usize).min(self.cols);
            let rows = (row - radius / 2.0).max(0.0) as usize..((row + radius / 2.0) as usize).min(self.rows);
            rows.flat_map(|r| span.clone().map(move |c| (r, c))).filter(|&(r, c)| self.cells[r * self.cols + c].is_some()).count()
        };
        let (left, right) = (2.0 * radius + 1.0, cols - 2.0 * radius - 1.0);
        let col = match covered(left).cmp(&covered(right)) {
            std::cmp::Ordering::Less => left,
            std::cmp::Ordering::Greater => right,
            std::cmp::Ordering::Equal => if rng.bool() { left } else { right },
        };
        self.sun = Some(Sun::new((col, row), radius, rng));
    }

    /// Advances the animation by `dt` seconds
    pub fn tick(&mut self, dt: f64) {
        self.time += dt;
        if let Some(fall) = &mut self.fall {
            fall.tick(dt);
        }
        // Clouds move with the same gusts as the falling leaves
        let wind = self.fall.as_ref().map_or(0.0, |fall| fall.wind.speed());
        if let Some(clouds) = &mut self.clouds {
            clouds.tick(dt, wind);
        }
    }

    /// Trees and ground, then the sun and the clouds on blank cells, the falling leaves over
    /// them, and leaves lit where the sun rays cross them
    fn frame(&self) -> Frame {
        let mut cells = self.cells.clone();
        let beams = self.sun.as_ref().map(|sun| sun.beams(self.time));
        if let (Some(sun), Some(beams)) = (&self.sun, &beams) {
            sun.paint(self.time, beams, self.glyphs, (self.cols, self.width), &self.cells, &mut cells);
        }
        if let Some(clouds) = &self.clouds {
            clouds.paint(beams.as_ref(), &mut cells);
        }
        let mut lit = self.leaf_cells.clone();
        for leaf in self.fall.iter().flat_map(|fall| &fall.leaves) {
            let (col, row) = leaf.cell();
            if let Some(idx) = self.index(col, row).filter(|&idx| self.cells[idx].is_none()) {
                cells[idx] = Some(Cell { glyph: leaf.glyph, color: leaf.color });
                lit.push(idx);
            }
        }
        if let Some(beams) = &beams {
            for idx in lit {
                let light = beams.light(idx % self.cols, idx / self.cols);
                if let Some(cell) = cells[idx].as_mut().filter(|_| light > 0.0) {
                    cell.color = FallPalette::lit(cell.color, light);
                }
            }
        }
        Frame(cells)
    }

    /// Writes the whole frame with 24-bit color escapes. With `positioned`, each row starts
    /// with a cursor move and ends with an erase to end of line instead of a newline, so a
    /// redraw overwrites the screen without clearing it first.
    pub fn write_frame(&self, out: &mut impl Write, positioned: bool) -> io::Result<Frame> {
        let frame = self.frame();
        for (row, cells) in frame.0.chunks(self.cols.max(1)).enumerate() {
            if positioned {
                queue!(out, MoveTo(0, row as u16))?;
            }
            let end = cells.iter().rposition(Option::is_some).map_or(0, |i| i + 1);
            let mut color = None;
            for cell in &cells[..end] {
                match cell {
                    None => queue!(out, Print(' '))?,
                    Some(cell) => {
                        if color != Some(cell.color) {
                            queue!(out, SetForegroundColor(cell.color))?;
                            color = Some(cell.color);
                        }
                        queue!(out, Print(cell.glyph))?;
                    }
                }
            }
            queue!(out, ResetColor)?;
            if positioned {
                queue!(out, Clear(ClearType::UntilNewLine))?;
            } else {
                queue!(out, Print('\n'))?;
            }
        }
        Ok(frame)
    }

    /// Writes the cells that differ from `shown`, each with a cursor move
    pub fn write_changes(&self, shown: &Frame, out: &mut impl Write) -> io::Result<Frame> {
        let frame = self.frame();
        if frame.0.len() != shown.0.len() {
            return self.write_frame(out, true);
        }
        let mut color = None;
        for (idx, (old, new)) in shown.0.iter().zip(&frame.0).enumerate() {
            if old == new {
                continue;
            }
            queue!(out, MoveTo((idx % self.cols) as u16, (idx / self.cols) as u16))?;
            match new {
                None => queue!(out, Print(' '))?,
                Some(cell) => {
                    if color != Some(cell.color) {
                        queue!(out, SetForegroundColor(cell.color))?;
                        color = Some(cell.color);
                    }
                    queue!(out, Print(cell.glyph))?;
                }
            }
        }
        if color.is_some() {
            queue!(out, ResetColor)?;
        }
        Ok(frame)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Leaves fall at 2 rows/s at most and no slower than SPEED allows. A respawn resets the
    /// leaf age, and those steps are skipped.
    #[test]
    fn leaves_fall_at_most_two_rows_per_second() {
        for seed in 0..20 {
            let mut canvas = Canvas::new(155, 48, Glyphs::Nerd);
            canvas.draw(None, seed);
            let dt = 0.1;
            for _ in 0..300 {
                let before: Vec<(f64, f64)> =
                    canvas.fall.as_ref().unwrap().leaves.iter().map(|l| (l.row, l.age)).collect();
                canvas.tick(dt);
                for (&(row, age), leaf) in before.iter().zip(&canvas.fall.as_ref().unwrap().leaves) {
                    if leaf.age < age {
                        continue;
                    }
                    let fallen = leaf.row - row;
                    assert!(fallen <= 2.0 * dt + 1e-9, "seed {seed}: {fallen} rows in {dt} s");
                    assert!(fallen >= Fall::SPEED.0 * dt - 1e-9, "seed {seed}: {fallen} rows in {dt} s");
                }
            }
        }
    }

    /// Leaves from a back tree have its shade, so none are brighter than their source cell allows
    #[test]
    fn falling_leaves_keep_tree_shade() {
        let mut canvas = Canvas::new(200, 48, Glyphs::Nerd);
        canvas.draw(None, 3);
        let fall = canvas.fall.as_ref().unwrap();
        assert!(fall.sources.iter().any(|&(_, _, shade)| shade < 1.0), "scene has a back tree");
        let mut fall = Fall { rng: fastrand::Rng::with_seed(1), ..canvas.fall.take().unwrap() };
        for _ in 0..200 {
            let leaf = fall.spawn();
            let (col, row) = (leaf.col.floor() as usize, leaf.row.floor() as usize);
            let &(_, _, shade) = fall.sources.iter().find(|&&(c, r, _)| c == col && r == row).unwrap();
            assert!(leaf.color == FallPalette::shade(fall.palette.leaf(col as isize, row as isize), shade * Fall::ICON_DIM));
        }
    }
}


