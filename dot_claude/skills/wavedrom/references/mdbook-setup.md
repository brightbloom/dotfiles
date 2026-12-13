# Wiring WaveDrom into mdbook

Working reference for the setup described in `SKILL.md`.

## 1. Vendor the libraries

```bash
cd theme
curl -sSfL -o wavedrom.min.js \
  https://cdnjs.cloudflare.com/ajax/libs/wavedrom/3.5.0/wavedrom.min.js
curl -sSfL -o wavedrom-skin-default.js \
  https://cdnjs.cloudflare.com/ajax/libs/wavedrom/3.5.0/skins/default.js
```

The skin ships as `default.js`, which is too generic a name to sit in a shared
`theme/` directory. Rename it.

Sanity-check both files before trusting them. A failed CDN fetch can land an
HTML error page with a `.js` name:

```bash
head -c 200 wavedrom-skin-default.js | grep -qi "<html" && echo "BAD DOWNLOAD"
grep -o "WaveSkin\.[a-zA-Z]*" wavedrom-skin-default.js | sort -u   # -> WaveSkin.default
grep -o "ProcessAll" wavedrom.min.js | head -1                     # -> ProcessAll
```

## 2. book.toml

Order matters: skin defines `WaveSkin`, the lib consumes it, the init script
drives both.

```toml
[output.html]
additional-js = [
  "theme/mermaid.min.js",
  "theme/mermaid-init.js",
  "theme/wavedrom-skin-default.js",
  "theme/wavedrom.min.js",
  "theme/wavedrom-init.js",
]
```

## 3. theme/wavedrom-init.js

```js
// Renders ```wavedrom fenced code blocks as WaveDrom timing diagrams.
//
// mdbook emits a fenced block as <pre><code class="language-wavedrom">. WaveDrom
// instead looks for <script type="WaveDrom"> elements, so each code block is
// converted to that form before WaveDrom.ProcessAll() runs.
(() => {
    const darkThemes = ['ayu', 'navy', 'coal'];

    function isDark() {
        for (const cssClass of document.documentElement.classList) {
            if (darkThemes.includes(cssClass)) return true;
        }
        return false;
    }

    function convert() {
        const blocks = document.querySelectorAll(
            'pre > code.language-wavedrom, pre > code.wavedrom'
        );
        const containers = [];

        blocks.forEach((code, i) => {
            const script = document.createElement('script');
            script.type = 'WaveDrom';
            script.id = 'WaveDrom_Display_' + i;
            script.textContent = code.textContent;

            const wrapper = document.createElement('div');
            wrapper.className = 'wavedrom-diagram';
            wrapper.appendChild(script);

            code.parentElement.replaceWith(wrapper);
            containers.push(wrapper);
        });

        return containers;
    }

    function render() {
        const containers = convert();
        if (containers.length === 0) return;
        if (typeof WaveDrom === 'undefined') return;

        WaveDrom.ProcessAll();

        // WaveDrom emits a fixed pixel width plus overflow="hidden". A diagram
        // wider than the mdbook content column is clipped rather than scaled, so
        // drop the fixed size and let the viewBox scale it to the column.
        containers.forEach((c) => {
            const svg = c.querySelector('svg');
            if (!svg) return;
            const w = svg.getAttribute('width');
            const h = svg.getAttribute('height');
            if (w && h && !svg.getAttribute('viewBox')) {
                svg.setAttribute('viewBox', '0 0 ' + w + ' ' + h);
            }
            svg.removeAttribute('width');
            svg.removeAttribute('height');
            svg.setAttribute('preserveAspectRatio', 'xMinYMin meet');
            svg.style.width = '100%';
            svg.style.height = 'auto';
            svg.style.overflow = 'visible';
        });

        if (isDark()) {
            containers.forEach((c) => {
                c.style.filter = 'invert(1) hue-rotate(180deg)';
            });
        }
    }

    if (document.readyState === 'loading') {
        document.addEventListener('DOMContentLoaded', render);
    } else {
        render();
    }
})();
```

The dark-theme handling above only reads the theme at load. To match
`mermaid-init.js`, add click listeners on the theme buttons that reload the page
when crossing between light and dark.

## 4. Standalone test harness

Use this to isolate whether a failure is in the libraries or in the diagram
source. It runs the same conversion the init script does and reports the result
in `document.title`.

```html
<html><body>
<pre><code class="language-wavedrom">{ signal: [
  { name: "REQ", wave: "0.1..0.." },
  { name: "ACK", wave: "0..1..0." }
]}</code></pre>
<script src="file:///ABS/PATH/theme/wavedrom-skin-default.js"></script>
<script src="file:///ABS/PATH/theme/wavedrom.min.js"></script>
<script>
window.__r = {};
try {
  window.__r.wd = typeof WaveDrom;
  window.__r.skin = typeof WaveSkin;
  const blocks = document.querySelectorAll('pre > code.language-wavedrom');
  window.__r.blocks = blocks.length;
  blocks.forEach((code, i) => {
    const s = document.createElement('script');
    s.type = 'WaveDrom';
    s.id = 'WaveDrom_Display_' + i;
    s.textContent = code.textContent;
    const w = document.createElement('div');
    w.className = 'wavedrom-diagram';
    w.appendChild(s);
    code.parentElement.replaceWith(w);
  });
  WaveDrom.ProcessAll();
  window.__r.svgs = document.querySelectorAll('.wavedrom-diagram svg').length;
} catch (e) { window.__r.err = e.message; }
document.title = JSON.stringify(window.__r);
</script></body></html>
```

```bash
"$CHROME" --headless=new --disable-gpu --no-sandbox \
  --virtual-time-budget=5000 --dump-dom "file://$PWD/t.html" 2>/dev/null \
  | grep -o "<title>[^<]*</title>"
```

Expect `{"wd":"object","skin":"object","blocks":1,"svgs":1}`. If `svgs` is 1 here
but the real page shows nothing, the problem is the page (clipping, cache), not
WaveDrom.

## 5. Locating the figure for a cropped screenshot

Load the built page in an iframe so the SVG's position can be measured, then
crop the full-page screenshot to that region.

```html
<html><body>
<iframe id=f src="file:///ABS/PATH/book/page.html"
        style="width:1000px;height:2600px;border:0"></iframe>
<script>
setTimeout(() => {
  const d = document.getElementById('f').contentDocument;
  const s = d.querySelector('.wavedrom-diagram svg');
  const r = s ? s.getBoundingClientRect() : null;
  document.title = r
    ? JSON.stringify({top: Math.round(r.top), h: Math.round(r.height)})
    : 'NO_SVG';
}, 4000);
</script></body></html>
```

Run it with `--allow-file-access-from-files` so the iframe's DOM is reachable,
then crop with `sips` using the reported `top` and `h`.
