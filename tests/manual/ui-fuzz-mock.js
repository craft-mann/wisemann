// Install as the init script of a page that serves the UI (`dist/`), before the app starts. It stands in for the
// desktop core (`window.__TAURI__`) so the UI's real data calls run in a plain browser, each answering after a
// random delay of up to LAG ms. That is what lets a task finish after its screen is gone, which the demo path
// (calls that fail at once) can never do. Then run ui-fuzz.js on the page.
(() => {
  const LAG = +(new URLSearchParams(location.search).get('lag')) || 300;
  const wait = () => new Promise((r) => setTimeout(r, Math.random() * LAG));
  const now = Math.floor(Date.now() / 1000);
  const stats = { sources: 1, files: 3, passages: 40, pending: 0, needs_ocr: 0, failed: 0, unsupported: 0, types: { pdf: 2, docx: 1 }, last_indexed: now };
  const collections = ['Contracts', 'Handbook'].map((n, i) => ({ id: 'c' + i, name: n, created_at: now, updated_at: now, strict_citations: true, stats }));
  const answer = { thread_id: 't1', message_id: 'm1', status: 'not_found', text: '', citations: [], removed_sentences: 0, model_id: null, latency_ms: 5 };
  const data = {
    collection_list: () => collections,
    source_list: () => [{ id: 's1', collection_id: 'c0', path: '/tmp/docs', kind: 'folder', recursive: true, watching: true }],
    collection_files: () => ['a.pdf', 'b.pdf', 'c.docx'].map((f, i) => ({ id: 'f' + i, source_id: 's1', path: '/tmp/docs/' + f, mime: 'application/pdf', size: 1000, status: 'ok', error_code: null, pages: 3, passages: 10, indexed_at: now })),
    thread_list: () => [{ id: 't1', collection_id: 'c0', title: 'Notice period?', created_at: now, messages: 2, citations: 1, not_found: false }],
  };
  const fail = () => { throw { code: 'INTERNAL', message: 'mock: not available' }; };
  window.__TAURI__ = {
    core: {
      invoke: async (cmd, args) => {
        await wait();
        if (cmd === 'action') return (data[args.name] || fail)();
        if (cmd === 'ask_stream') return answer;
        if (cmd === 'pick_paths') return [];
        return null;
      },
    },
    event: { listen: async () => () => {} },
  };
})();
