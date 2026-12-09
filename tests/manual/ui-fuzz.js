// With the mock core (ui-fuzz-mock.js, installed as the page's init script, no `?demo=1`) the UI's real data calls run with
// random delays, which is what finds tasks that finish after their screen is gone.
// Random walk over the UI in a browser with `?demo=1` (serve `dist/`): clicks visible controls, presses keys,
// types, and reports every console error / uncaught error with the step that caused it. A panic in the UI's
// WebAssembly shows up here as "panicked at ..." or "unreachable"; serve a debug build (`trunk build`, not
// `--release`) to get the Rust file and line of the signal that was used after it was disposed. Seed: `?demo=1&seed=7` in the URL.
async ({ seed = +new URLSearchParams(location.search).get('seed') || 1, steps = 300 } = {}) => {
  const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
  let s = seed >>> 0;
  const rnd = () => ((s = (s * 1664525 + 1013904223) >>> 0) / 4294967296);
  const pick = (a) => a[Math.floor(rnd() * a.length)];
  const errors = [];
  let step = 0;
  let last = '';
  const trail = [];
  let viewerOpen = 0, viewerPdf = 0, citations = 0, scanLabels = 0;
  const origError = console.error;
  console.error = (...a) => {
    errors.push({ step, last, trail: trail.slice(-6), msg: String(a[0]).replace(/panicked at \S+\n/, '').slice(0, 200) });
    origError.apply(console, a);
  };
  const onErr = (e) => errors.push({ step, last, msg: 'uncaught: ' + String(e.message || e.reason).slice(0, 160) });
  window.addEventListener('error', onErr);
  window.addEventListener('unhandledrejection', onErr);

  // Things a random walk should not do even in the demo: leave the page or pick files.
  const skip = /quit|wipe|delete all|erase|download|install|add folder|add file|choose|pick/i;
  const visible = (e) => e.offsetParent !== null && !e.disabled;
  const controls = () =>
    [...document.querySelectorAll('button, a.wm-nav-item, [role=tab], [role=switch], [role=menuitem], [role=menuitemradio], [role=menuitemcheckbox], a[href="#"]')]
      .filter(visible)
      .filter((e) => !skip.test((e.getAttribute('aria-label') || e.textContent || '').trim()));
  const keys = [
    { key: 'Escape' }, { key: 'ArrowLeft' }, { key: 'ArrowRight' }, { key: 'PageUp' }, { key: 'PageDown' },
    { key: ']', metaKey: true }, { key: 'Enter', metaKey: true }, { key: 'n', metaKey: true },
    { key: ',', metaKey: true }, { key: 'k', metaKey: true }, { key: 'a' }, { key: 'Tab' },
  ];
  const words = ['hello', 'What is the release plan?', 'Who is the CEO?', 'Lương thử việc?', 'leave days', ''];

  // Viewer steps (B2): open a cited file, change page, Esc, switch to another answer or citation while it
  // loads, close during the load. They run often, since the viewer is where a task most easily outlives its screen.
  const opens = () => [...document.querySelectorAll('.wm-source a[href="#"], a.wm-citation')].filter(visible);
  const viewerStep = () => {
    const open = !!document.querySelector('.wm-viewer');
    const r2 = rnd();
    if (!open || r2 < 0.3) {
      const o = opens();
      if (o.length) { const el = pick(o); last = 'open citation ' + (el.textContent || '').trim().slice(0, 20); el.click(); return true; }
      // No citation on screen yet: ask a question so there are some.
      const ta = document.querySelector('textarea#ask, textarea');
      if (ta && visible(ta) && !document.querySelector('.wm-chat [role=status], .wm-thinking')) {
        last = 'ask a question';
        ta.focus(); ta.value = 'What is the notice period?'; ta.dispatchEvent(new Event('input', { bubbles: true }));
        ta.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true }));
        return true;
      }
      return false;
    }
    if (r2 < 0.55) {
      const b = [...document.querySelectorAll('.wm-viewer button[aria-label]')].filter(visible);
      if (b.length) { const el = pick(b); last = 'viewer ' + el.getAttribute('aria-label'); el.click(); return true; }
    }
    if (r2 < 0.8) { last = 'viewer key Escape'; window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true })); return true; }
    const k = pick(['ArrowRight', 'ArrowLeft', 'PageDown', 'PageUp']);
    last = 'viewer key ' + k;
    window.dispatchEvent(new KeyboardEvent('keydown', { key: k, bubbles: true, cancelable: true }));
    return true;
  };

  for (step = 1; step <= steps; step++) {
    const r = rnd();
    try {
      if (r < 0.3 && viewerStep()) {
        // done
      } else if (r < 0.6) {
        const c = controls();
        if (c.length) {
          const el = pick(c);
          last = 'click ' + (el.getAttribute('aria-label') || el.textContent || el.tagName).trim().slice(0, 40);
          el.click();
        }
      } else if (r < 0.85) {
        const k = pick(keys);
        last = 'key ' + (k.metaKey ? 'Cmd+' : '') + k.key;
        window.dispatchEvent(new KeyboardEvent('keydown', { ...k, bubbles: true, cancelable: true }));
      } else {
        const ta = document.querySelector('textarea, input[type=text], input:not([type])');
        if (ta && visible(ta)) {
          const w = pick(words);
          last = 'type ' + w.slice(0, 20);
          ta.focus();
          ta.value = w;
          ta.dispatchEvent(new Event('input', { bubbles: true }));
          if (rnd() < 0.5) ta.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true }));
        }
      }
    } catch (e) {
      errors.push({ step, last, msg: 'thrown: ' + String(e).slice(0, 160) });
    }
    if (document.querySelector('.wm-viewer')) { viewerOpen++; if (document.querySelector('.wm-pdf-page')) viewerPdf++; }
    citations = Math.max(citations, document.querySelectorAll('.wm-source').length);
    if ([...document.querySelectorAll('.wm-source__loc')].some((e) => /scan|quét/i.test(e.textContent))) scanLabels++;
    trail.push(step + ':' + last);
    await sleep(60 + Math.floor(rnd() * 120));
  }
  await sleep(2500);
  console.error = origError;
  window.removeEventListener('error', onErr);
  window.removeEventListener('unhandledrejection', onErr);
  const distinct = [];
  for (const e of errors) if (!e.msg.startsWith('uncaught') && !distinct.some((d) => d.last === e.last)) distinct.push(e);
  return { seed, steps, viewerOpenSteps: viewerOpen, viewerPdfSteps: viewerPdf, maxSourceCards: citations, stepsShowingScanLabel: scanLabels, total: errors.length, distinct: distinct.slice(0, 12), heading: document.querySelector('h1,h2')?.textContent };
}
