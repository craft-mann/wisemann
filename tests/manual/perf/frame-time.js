// NFR-PERF-07: longest frame while an answer streams and a collection indexes. Paste into the Web Inspector console
// of the app (debug build: `make bundle-dev` or `cargo tauri dev`; a shipping bundle has no inspector), then ask a
// question in a collection that is indexing. After 60 s it logs the result; read it with `window.__frames`.
(() => {
  const SECONDS = 60, LIMIT = 32;
  const gaps = [];
  let last = performance.now(), stop = last + SECONDS * 1000;
  const tick = (t) => {
    gaps.push(t - last); last = t;
    if (t < stop) requestAnimationFrame(tick);
    else {
      const sorted = [...gaps].sort((a, b) => a - b);
      window.__frames = {
        seconds: SECONDS, frames: gaps.length, max_ms: +sorted[sorted.length - 1].toFixed(1),
        p99_ms: +sorted[Math.floor(sorted.length * 0.99)].toFixed(1),
        over_limit: gaps.filter((g) => g > LIMIT).length, limit_ms: LIMIT,
      };
      console.log('NFR-PERF-07', JSON.stringify(window.__frames));
    }
  };
  requestAnimationFrame(tick);
  console.log(`sampling frames for ${SECONDS} s: ask a question now, with a collection indexing`);
})();
