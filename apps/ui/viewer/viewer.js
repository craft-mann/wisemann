// The document viewer's PDF side (PDF.js). It makes no network requests: the file arrives as bytes from the app,
// scripting, eval and external fonts are off. Exposes `window.wmViewer` for the Leptos UI.
import * as pdfjs from "./pdf.min.mjs";

pdfjs.GlobalWorkerOptions.workerSrc = new URL("./pdf.worker.min.mjs", import.meta.url).href;

let doc = null;
let generation = 0;

const norm = (s) => s.toLowerCase().replace(/\s+/g, " ").trim();

/** Mark `quote` in the text layer. Returns the first mark, or null when it is not found. The text layer is
 * transparent text over the canvas, so a mark is a coloured box behind part of a span. Longer to shorter
 * prefixes of the quote are tried, since a quote can span lines and the parser's text may differ in spacing. */
function highlight(layer, quote) {
  const spans = Array.from(layer.querySelectorAll("span")).filter(
    (s) => !s.querySelector("span") && s.textContent.trim() !== "",
  );
  const pieces = [];
  let all = "";
  for (const s of spans) {
    const t = s.textContent.replace(/\s+/g, " ");
    const start = all.length;
    all += t.toLowerCase();
    pieces.push({ s, t, start, end: all.length });
    all += " ";
  }
  const words = norm(quote).split(" ").filter(Boolean);
  for (const n of [words.length, 24, 14, 8, 5]) {
    if (n > words.length || n < 3) continue;
    const q = words.slice(0, n).join(" ");
    const at = all.indexOf(q);
    if (at < 0) continue;
    const to = at + q.length;
    let first = null;
    for (const p of pieces) {
      if (p.end <= at || p.start >= to) continue;
      const a = Math.max(at, p.start) - p.start;
      const b = Math.min(to, p.end) - p.start;
      const m = document.createElement("mark");
      m.textContent = p.t.slice(a, b);
      p.s.textContent = "";
      p.s.append(p.t.slice(0, a), m, p.t.slice(b));
      first ??= m;
    }
    return first;
  }
  return null;
}

// `d` is the document this call started with: `doc` itself can be closed or replaced while a page renders.
async function draw(d, host, pageNo, scale, quote, token) {
  const page = await d.getPage(pageNo);
  const base = page.getViewport({ scale: 1 });
  const width = Math.max(host.clientWidth - 32, 200);
  const vp = page.getViewport({ scale: (width / base.width) * scale });
  const dpr = window.devicePixelRatio || 1;

  const wrap = document.createElement("div");
  wrap.className = "wm-pdf-page";
  wrap.style.width = `${vp.width}px`;
  wrap.style.height = `${vp.height}px`;
  const canvas = document.createElement("canvas");
  canvas.width = Math.floor(vp.width * dpr);
  canvas.height = Math.floor(vp.height * dpr);
  canvas.style.width = `${vp.width}px`;
  canvas.style.height = `${vp.height}px`;
  const layer = document.createElement("div");
  layer.className = "wm-pdf-text";
  // PDF.js sizes the text layer from these (its own stylesheet normally sets them).
  layer.style.setProperty("--scale-factor", String(vp.scale));
  layer.style.setProperty("--total-scale-factor", String(vp.scale));
  layer.style.setProperty("--scale-round-x", "1px");
  layer.style.setProperty("--scale-round-y", "1px");
  // Under the page's text: the highlight boxes, so the text stays crisp on top of them.
  const under = document.createElement("div");
  under.className = "wm-pdf-under";
  wrap.append(under, canvas, layer);

  await page.render({
    canvasContext: canvas.getContext("2d"),
    // Transparent, so the boxes underneath show through (the paper behind is white).
    background: "rgba(255, 255, 255, 0)",
    viewport: vp,
    transform: dpr === 1 ? null : [dpr, 0, 0, dpr, 0, 0],
  }).promise;
  const text = new pdfjs.TextLayer({
    textContentSource: page.streamTextContent(),
    container: layer,
    viewport: vp,
  });
  await text.render();
  if (token !== generation) return { pages: d.numPages, found: false };

  const mark = quote ? highlight(layer, quote) : null;
  host.replaceChildren(wrap);
  let target = null;
  if (mark) {
    // Paint a box under each line the marks cover. Measured after the page is in the document.
    const origin = wrap.getBoundingClientRect();
    for (const m of layer.querySelectorAll("mark")) {
      for (const r of m.getClientRects()) {
        const box = document.createElement("div");
        box.className = "wm-pdf-box";
        box.style.left = `${r.left - origin.left}px`;
        box.style.top = `${r.top - origin.top}px`;
        box.style.width = `${r.width}px`;
        box.style.height = `${r.height}px`;
        under.append(box);
        target ??= box;
      }
    }
  }
  if (target) target.scrollIntoView({ block: "center", inline: "nearest" });
  return { pages: d.numPages, found: mark !== null, has_text: layer.childElementCount > 0 };
}

window.wmViewer = {
  /** Load a PDF from bytes and draw `page` into `host` with `quote` marked. */
  async open(host, bytes, page, quote, scale) {
    const token = ++generation;
    if (doc) {
      const old = doc;
      doc = null;
      await old.destroy();
    }
    const loaded = await pdfjs.getDocument({
      data: bytes,
      isEvalSupported: false,
      enableScripting: false,
      useSystemFonts: false,
      disableFontFace: false,
    }).promise;
    // Closed, or another file opened, while this one loaded: do not keep it.
    if (token !== generation) {
      await loaded.destroy();
      return { pages: 1, found: false };
    }
    doc = loaded;
    return draw(loaded, host, Math.min(Math.max(page, 1), loaded.numPages), scale, quote, token);
  },
  /** Draw another page (or the same one at another zoom) of the loaded PDF. */
  async show(host, page, quote, scale) {
    const d = doc;
    if (!d) throw new Error("no document");
    const token = ++generation;
    return draw(d, host, Math.min(Math.max(page, 1), d.numPages), scale, quote, token);
  },
  async close() {
    generation++;
    const old = doc;
    doc = null;
    if (old) await old.destroy();
  },
};
