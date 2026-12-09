// Install as the init script of a page that serves the UI (`dist/`), before the app starts. It stands in for the
// desktop core (`window.__TAURI__`) so the UI's real data calls run in a plain browser, each answering after a
// random delay of up to LAG ms. That is what lets a task finish after its screen is gone, which the demo path
// (calls that fail at once) can never do. Then run ui-fuzz.js on the page.
(() => {
  const LAG = +(new URLSearchParams(location.search).get('lag')) || 300;
  const wait = () => new Promise((r) => setTimeout(r, Math.random() * LAG));
  const now = Math.floor(Date.now() / 1000);
  const fail = (code = 'INTERNAL') => { throw { code, message: 'mock: not available' }; };
  const stats = { sources: 1, files: 3, passages: 40, pending: 0, needs_ocr: 0, failed: 0, unsupported: 0, types: { pdf: 2, docx: 1 }, last_indexed: now };
  const collections = ['Contracts', 'Handbook'].map((n, i) => ({ id: 'c' + i, name: n, created_at: now, updated_at: now, strict_citations: true, stats }));
  // A small valid PDF (3 pages, real text) so the viewer's PDF.js path runs for real.
  const pdfBytes = (() => {
    const objs = [];
    const add = (body) => { objs.push(body); return objs.length; };
    const font = add('<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>');
    const pages = [];
    const kids = [];
    const pagesId = objs.length + 1 + 3 * 2; // reserved below
    for (let p = 1; p <= 3; p++) {
      const text = `BT /F1 18 Tf 60 700 Td (Page ${p}. Notice period is ${p * 30} days after written notice.) Tj ET`;
      const content = add(`<< /Length ${text.length} >>\nstream\n${text}\nendstream`);
      const page = add(`<< /Type /Page /Parent ${pagesId} 0 R /MediaBox [0 0 612 792] /Contents ${content} 0 R /Resources << /Font << /F1 ${font} 0 R >> >> >>`);
      kids.push(`${page} 0 R`);
    }
    add(`<< /Type /Pages /Kids [${kids.join(' ')}] /Count 3 >>`);
    const root = add(`<< /Type /Catalog /Pages ${pagesId} 0 R >>`);
    let out = '%PDF-1.4\n';
    const at = [];
    objs.forEach((o, i) => { at.push(out.length); out += `${i + 1} 0 obj\n${o}\nendobj\n`; });
    const xref = out.length;
    out += `xref\n0 ${objs.length + 1}\n0000000000 65535 f \n` + at.map((n) => String(n).padStart(10, '0') + ' 00000 n \n').join('');
    out += `trailer\n<< /Size ${objs.length + 1} /Root ${root} 0 R >>\nstartxref\n${xref}\n%%EOF`;
    return new Uint8Array([...out].map((c) => c.charCodeAt(0)));
  })();
  const pick = (a) => a[Math.floor(Math.random() * a.length)];
  // Cited files: a text file, a Markdown file, a PDF page, a PDF that is gone, one too large, one that changed.
  const pool = [
    { kind: 'txt', path: '/tmp/docs/notes.txt', file_name: 'notes.txt', page: null, section: null, file_changed: false },
    { kind: 'md', path: '/tmp/docs/readme.md', file_name: 'readme.md', page: null, section: 'Notice', file_changed: false },
    { kind: 'pdf', path: '/tmp/docs/a.pdf', file_name: 'a.pdf', page: 1, section: null, file_changed: false },
    { kind: 'pdf', path: '/tmp/docs/b.pdf', file_name: 'b.pdf', page: 3, section: null, file_changed: false },
    { kind: 'gone', path: '/tmp/docs/gone.pdf', file_name: 'gone.pdf', page: 2, section: null, file_changed: false },
    { kind: 'big', path: '/tmp/docs/big.pdf', file_name: 'big.pdf', page: 1, section: null, file_changed: false },
    { kind: 'chg', path: '/tmp/docs/changed.docx', file_name: 'changed.docx', page: 4, section: null, file_changed: true },
    // Recognised from a scan (FR-COL-08): a scanned PDF page and a photo (no pages).
    { kind: 'pdf', path: '/tmp/docs/scan.pdf', file_name: 'scan.pdf', page: 2, section: null, file_changed: false, recognised: true },
    { kind: 'photo', path: '/tmp/docs/photo.jpg', file_name: 'photo.jpg', page: null, section: null, file_changed: false, recognised: true },
  ];
  const quote = 'Notice period is 30 days after written notice.';
  let serial = 0;
  const makeAnswer = () => {
    if (Math.random() < 0.15) return { thread_id: 't1', message_id: 'm' + ++serial, status: 'not_found', text: '', citations: [], removed_sentences: 0, model_id: null, latency_ms: 5 };
    const n = 1 + Math.floor(Math.random() * 4);
    const citations = Array.from({ length: n }, (_, i) => {
      const f = pick(pool);
      return { n: i + 1, passage_id: `${f.kind}-${serial}-${i}`, path: f.path, file_name: f.file_name, page: f.page, section: f.section,
        text: 'Intro. ' + quote + ' Closing words.', span_start: 7, span_end: 7 + quote.length, verified: true, file_changed: f.file_changed, recognised: !!f.recognised };
    });
    const text = 'The notice period is thirty days ' + citations.map((c) => `[${c.n}]`).join('') + '.';
    return { thread_id: 't1', message_id: 'm' + ++serial, status: 'complete', text, citations, removed_sentences: 0, model_id: 'mock', latency_ms: 5 };
  };
  const docText = (args) => {
    const kind = String(args.passage).split('-')[0];
    if (kind === 'chg') return { passage_id: args.passage, changed: true, blocks: [], mark_start: 0, mark_end: 0 };
    if (kind === 'gone') fail('NOT_FOUND');
    const md = kind === 'md';
    const body = 'Intro. ' + quote + ' Closing words.';
    return { passage_id: args.passage, changed: false, mark_start: 7, mark_end: 7 + quote.length, blocks: [
      { text: md ? '# Heading\n\nSome **text**.' : 'First paragraph.', page: null, section: null, markdown: md, start: 0 },
      { text: body, page: null, section: null, markdown: md, start: 30 },
      { text: 'Last paragraph.', page: null, section: null, markdown: md, start: 80 },
    ] };
  };
  const docBytes = (args) => {
    if (/gone/.test(args.path)) fail('NOT_FOUND');
    if (/big/.test(args.path)) fail('INVALID_INPUT');
    return pdfBytes;
  };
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
  window.__TAURI__ = {
    core: {
      invoke: async (cmd, args) => {
        await wait();
        if (cmd === 'action') return (data[args.name] || (() => fail()))();
        if (cmd === 'ask_stream') return makeAnswer();
        if (cmd === 'document_text') return docText(args);
        if (cmd === 'document_bytes') return docBytes(args);
        if (cmd === 'pick_paths') return [];
        return null;
      },
    },
    event: { listen: async () => () => {} },
  };
})();
