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
    settings_get: () => ({ careful: true, strict_default: true, agent_access: Math.random() < 0.5 }),
    settings_set: () => ({}),
    catalog_list: () => [
      { id: 'qwen3-8b-q4_k_m', role: 'answer', name: 'Qwen3 8B', size_bytes: 5e9, estimate_bytes: 7e9, fit: 'fits', context_tokens: 8192, recommended: true, installed: true },
      { id: 'qwen3-4b-q4_k_m', role: 'answer', name: 'Qwen3 4B', size_bytes: 2.5e9, estimate_bytes: 4e9, fit: 'fits', context_tokens: 8192, recommended: false, installed: false },
      { id: 'bge-m3-q8_0', role: 'embed', name: 'BGE-M3', size_bytes: 6e8, estimate_bytes: 9e8, fit: 'fits', context_tokens: 8192, recommended: true, installed: true },
    ],
    model_list: () => [
      { id: 'qwen3-8b-q4_k_m', role: 'answer', engine: 'llama', status: 'ready', size_bytes: 5e9, downloaded_bytes: 5e9, error_code: null },
      { id: 'qwen3-4b-q4_k_m', role: 'answer', engine: 'llama', status: Math.random() < 0.5 ? 'downloading' : 'ready', size_bytes: 2.5e9, downloaded_bytes: 1e9, error_code: null },
    ],
    model_download: () => ({}),
    system_info: () => ({ chip: 'Apple M4 Pro', memory_bytes: 48e9, metal_budget_bytes: 40e9, disk_free_bytes: 200e9, macos_version: '26.1' }),
    agent_status: () => ({ agent_access: true, version: '0.2.1', data_dir: '/tmp/wm' }),
    agent_client_list: () => [{ id: 'a1', name: 'Claude Code', path: '/usr/local/bin/claude', approved: Math.random() < 0.5, allow_read: false, first_seen: now, last_used: now }],
    agent_activity_list: () => [{ at: now, client: 'Claude Code', action: 'collection_list', result: 'ok' }],
    // Sometimes a confirmation is waiting, so the poll sees the list change.
    confirmation_list: () => (Math.random() < 0.4 ? [{ id: 'k1', client: 'Claude Code', action: 'collection_delete', params: {}, requested_at: now, reads_content: false }] : []),
    confirmation_answer: () => ({}),
    compare: () => ({
      message_id: 'm1', title: 'Notice period', summary: 'Two versions differ.', removed: 0, model_id: null, latency_ms: 5,
      columns: [1, 2].map((n) => ({ n, passage_id: 'p' + n, file_name: 'v' + n + '.pdf', page: n, section: null, text: 'Notice is 30 days.', span_start: 0, span_end: 10, superseded_by: null })),
      rows: [{ aspect: 'Notice', cells: [{ n: 1, text: '30 days' }, { n: 2, text: '60 days' }] }],
    }),
    thread_get: () => ({
      summary: { id: 't1', collection_id: 'c0', title: 'Notice period?', created_at: now, messages: 2, citations: 0, not_found: true },
      messages: [
        { id: 'm0', role: 'user', content: 'Notice period?', status: 'complete', created_at: now, citations: [] },
        { id: 'm1', role: 'assistant', content: '', status: 'not_found', created_at: now, citations: [] },
      ],
    }),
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
