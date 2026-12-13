---
name: wavedrom
description: Author and debug WaveDrom digital timing diagrams, including wiring WaveDrom into an mdbook. Use when a task calls for a timing diagram, waveform diagram, or signal-level-over-time figure (GPIO handshakes, bus transactions, reset/enable sequencing), or when an existing WaveDrom diagram renders blank, clipped, or with garbled labels.
allowed-tools:
  - Read
  - Write
  - Edit
  - Bash
---

# WaveDrom timing diagrams

Mermaid has no waveform diagram type at any version. Its registered types are
flowchart, sequence, class, state, ER, journey, gantt, pie, quadrant,
requirement, gitGraph, C4, mindmap, timeline, sankey, xychart, block, packet,
kanban, architecture, radar, treemap, and a few others. `packet` is a byte-layout
diagram, not a waveform. Upgrading mermaid does not add one. **A request for a
timing diagram means WaveDrom (or a hand-drawn SVG), not mermaid.**

A `sequenceDiagram` is not a substitute. It shows messages between actors; a
timing diagram shows levels over time. For level-triggered signals, where the
point is often that a level *stays* high across several events, the sequence
diagram loses the information the reader needs.

## Wave string syntax

One character per time slot. All strings in a diagram should be the same length.

| Char | Meaning |
|------|---------|
| `0` | drive low at this slot |
| `1` | drive high at this slot |
| `.` | hold previous level for one more slot |
| `x` | don't care |
| `z` | high impedance |
| `|` | gap / time-discontinuity marker (drawn across every row at that column) |
| `2`-`9` | data bus states, labelled from the `data` array |

```
{ signal: [
  { name: "REQ", wave: "0..1....0..." },
  { name: "ACK", wave: "0...1..0...." }
  ]
}
```

Optional `config: { hscale: N }` widens each slot. `head`/`foot` add titles.
`edge` with `node` markers draws annotated arrows between points.

## Rules that matter

**Compute slot positions, don't hand-count.** Getting "B rises exactly one slot
after A" right by eye across six rows of dots fails repeatedly. Generate the
strings from a dict of `{slot: level}` and assert the relationships:

```python
N = 28
def wave(ev, n=N):
    return "".join(ev.get(i, '.') for i in range(n))

sig = {
  "REQ": {0:'0', 7:'1', 12:'0'},
  "ACK": {0:'0', 8:'1', 13:'0'},
}
out = {k: wave(v) for k, v in sig.items()}
# then assert: ACK rise == REQ rise + 1, all lengths equal, etc.
```

Print the edge slots and check each intended relationship before pasting.

**A causal lag needs at least one full slot.** Two signals given the same slot
render as one simultaneous transition, which reads as "these happen together"
rather than "this one caused that one". One slot is the minimum visible lag, so
budget total slots to keep that one slot wide enough to see.

**Simultaneous transitions must share a slot exactly.** The inverse of the
above. If a fault drops three signals at once, all three get the same slot
number.

**Keep the total slot count low.** In a typical doc column (~750 px), 40 slots
compresses each to ~19 px and a one-slot lag becomes invisible. Roughly 20-30
slots is the ceiling for a column-width figure. Prefer fewer slots over
`hscale`, which grows the SVG rather than the per-slot width relative to it.

**`edge` annotation labels collide.** Two labelled spans close together overlap
into unreadable glyph soup (`ɥaɔcharg b PLL lock...`). Prefer prose below the
figure over crowded in-diagram labels. If you do use them, render and read the
output.

**Use `|` for long intervals.** When one interval dwarfs the others (a
multi-second precharge next to microsecond handshakes), draw it short and put a
`|` in it. The break marker is drawn on every row at that column, so place it in
a column where every signal is stable.

## Wiring into mdbook

mdbook has no WaveDrom preprocessor. Fenced blocks arrive as
`<pre><code class="language-wavedrom">`, but WaveDrom looks for
`<script type="WaveDrom">`, so an init script must convert them.

1. Vendor `wavedrom.min.js` and the skin (`default.js`, worth renaming to
   `wavedrom-skin-default.js`) into `theme/`.
2. Add all three files to `additional-js` in `book.toml`, **skin before lib
   before init**.
3. Write the init script: query `pre > code.language-wavedrom`, replace each
   `<pre>` with a `div` containing a `<script type="WaveDrom">` whose
   `textContent` is the code text, then call `WaveDrom.ProcessAll()`.

Two fixes the init script must also apply:

- **Strip the fixed size.** WaveDrom emits `width`/`height` in pixels plus
  `overflow="hidden"`. A diagram wider than the content column is *clipped to
  nothing*, not scaled. Remove `width`/`height`, ensure a `viewBox`, and set
  `width: 100%; height: auto; overflow: visible`. Without this, a wide diagram
  is invisible with no error and no leftover code block.
- **Handle dark themes.** The default skin draws black strokes and text, which
  vanish on dark mdbook themes. A container `filter: invert(1)
  hue-rotate(180deg)` works; a proper dark skin is cleaner. Mirror
  `mermaid-init.js`'s reload-on-theme-switch listeners, since the theme is only
  read at load.

See `references/mdbook-setup.md` for a working init script.

## Verify by looking at the render

A DOM check is not verification. An SVG can be present, valid, and correctly
structured while being invisible (clipped) or unreadable (collided labels).
Both failure modes pass every `grep` and only show up in an image.

```bash
mdbook build
CHROME="/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
"$CHROME" --headless=new --disable-gpu --no-sandbox --hide-scrollbars \
  --virtual-time-budget=9000 --window-size=1000,2600 \
  --screenshot=out.png "file://$PWD/book/path/to/page.html"
```

To find the figure in a long page, measure it first, then crop (macOS `sips`):

```bash
# in a wrapper page with the doc in an iframe, report the svg's rect:
#   document.querySelector('.wavedrom-diagram svg').getBoundingClientRect()
sips -s format png --cropOffset $((TOP-8)) 0 -c $((H+20)) 995 out.png --out crop.png
sips -Z 1990 crop.png --out zoom.png   # 2x for legibility
```

Then read the image and check, specifically:

- every intended lag is visibly one slot, not coincident
- signals meant to move together are exactly aligned
- no overlapping text
- the figure is not cut off at the column edge

## Debugging a blank diagram

Work outward from the smallest failing piece.

1. Is the SVG in the DOM? `--dump-dom` and grep for `svgcontent`.
2. If yes, it is a **visibility** problem, not a rendering one. Check the `svg`
   tag for a fixed `width` larger than the column, plus `overflow="hidden"`.
3. If no SVG, test the libs in a standalone HTML harness with a two-signal
   diagram. If that works, the source is at fault; if not, the wiring is.
4. Check script order and that `WaveDrom` and `WaveSkin` are both defined.
5. If the DOM looks right and it still renders blank in the user's browser, it
   is a stale cache. `book.toml` `additional-js` changes do not reliably
   invalidate a running `mdbook serve`. Restart it, then hard-reload.
