async () => {
  const sleep = ms => new Promise(r => setTimeout(r, ms));
  const q = new URLSearchParams(location.search);
  const out = [];
  const keyRe = /^[a-z][a-z0-9]*(?:-[a-z0-9_]+)+$/;
  const scan = (state) => {
    const raw = new Set();
    const w = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
    while (w.nextNode()) { const t = w.currentNode.textContent.trim(); if (t && keyRe.test(t)) raw.add(t); }
    document.querySelectorAll('[aria-label],[placeholder],[title]').forEach(e => ['aria-label', 'placeholder', 'title'].forEach(a => { const v = e.getAttribute(a); if (v && keyRe.test(v)) raw.add(a + ':' + v); }));
    // NFR-A11Y-01: every control needs a name a screen reader can say.
    const name = (e) => (e.getAttribute('aria-label') || e.getAttribute('aria-labelledby') && document.getElementById(e.getAttribute('aria-labelledby'))?.textContent || e.textContent || e.getAttribute('title') || (e.id && document.querySelector(`label[for="${e.id}"]`)?.textContent) || e.getAttribute('placeholder') || '').trim();
    const unnamed = [...document.querySelectorAll('button, a[href], a[role], input, textarea, select, [role=button], [role=tab], [role=switch], [role=menuitem], [role=menuitemradio], [role=menuitemcheckbox]')]
      .filter(e => e.offsetParent !== null && !name(e))
      .map(e => e.outerHTML.slice(0, 90));
    const el = document.scrollingElement;
    const body = document.querySelector('.wm-main__body');
    out.push({
      state,
      theme: document.documentElement.getAttribute('data-theme'),
      lang: document.documentElement.getAttribute('lang'),
      rawKeys: [...raw],
      unnamed,
      pageHOverflow: el.scrollWidth > innerWidth + 1,
      bodyHOverflow: body ? body.scrollWidth > body.clientWidth + 1 : false,
      heading: (document.querySelector('h1,h2')?.textContent || '').trim().slice(0, 36),
      empty: document.body.innerText.trim().length < 20,
    });
  };
  const nav = () => [...document.querySelectorAll('a.wm-nav-item')];
  const type = (v) => { const ta = document.querySelector('textarea'); ta.value = v; ta.dispatchEvent(new Event('input', { bubbles: true })); };
  await sleep(1500);

  if (q.get('window') === 'quick') {
    scan('quick-empty');
    document.querySelector('[aria-haspopup=listbox]')?.click(); await sleep(250); scan('quick-switcher'); document.querySelector('[aria-haspopup=listbox]')?.click(); await sleep(150);
    [...document.querySelectorAll('section button.wm-btn')].find(b => b.textContent.length > 10)?.click(); await sleep(350); scan('quick-streaming');
    await sleep(2500); scan('quick-answer');
    return out;
  }
  if (q.get('onboarding')) {
    scan('onboarding-welcome');
    document.querySelector('.wm-btn--lg')?.click(); await sleep(500); scan('onboarding-models');
    [...document.querySelectorAll('button.wm-btn--primary')].pop()?.click(); await sleep(500); scan('onboarding-collection');
    return out;
  }
  if (q.get('confirm')) {
    scan('agent-confirm');
    return out;
  }

  // The main window.
  scan('ask-empty');
  document.querySelectorAll('aside .wm-tab')[1]?.click(); await sleep(300); scan('ask-history-tab'); document.querySelectorAll('aside .wm-tab')[0]?.click(); await sleep(200);
  const bar = [...document.querySelectorAll('main header .wm-btn-group > button')];
  bar[0]?.click(); await sleep(250); scan('ask-filter-types'); bar[0]?.click(); await sleep(150);
  bar[1]?.click(); await sleep(250); scan('ask-filter-date'); bar[1]?.click(); await sleep(150);
  type('How many days of annual leave do employees get?');
  document.querySelector('form.wm-composer button[type=submit]')?.click(); await sleep(1900); scan('ask-streaming');
  await sleep(4200); scan('ask-answer');
  [...document.querySelectorAll('.wm-answer__meta button')].pop()?.click(); await sleep(2000); scan('compare');
  document.querySelector('main header a')?.click(); await sleep(500);
  type('Who is the CEO of the company?');
  document.querySelector('form.wm-composer button[type=submit]')?.click(); await sleep(6000); scan('ask-not-found');
  // Collection screen
  [...document.querySelectorAll('main header .wm-btn-group > button')].pop()?.click(); await sleep(400); scan('manage-sources');
  document.querySelector('main header .wm-btn-group > button')?.click(); await sleep(250); scan('manage-more-menu');
  document.querySelector('.wm-menu .wm-menu__item')?.click(); await sleep(250); scan('manage-rename'); document.querySelector('.wm-dialog .wm-btn')?.click(); await sleep(200);
  document.querySelectorAll('main .wm-tab')[1]?.click(); await sleep(300); scan('manage-files');
  const add = [...document.querySelectorAll('main header .wm-btn-group > button')];
  add[2]?.click(); await sleep(250); scan('manage-add-menu'); add[2]?.click(); await sleep(150);
  [...document.querySelectorAll('main header .wm-btn-group > button')][0]?.click(); await sleep(200);
  document.querySelector('.wm-menu .wm-menu__item--danger')?.click(); await sleep(250); scan('manage-delete-dialog'); document.querySelector('.wm-dialog .wm-btn')?.click(); await sleep(200);
  // New collection dialog
  document.querySelector('button.wm-nav-item')?.click(); await sleep(250); scan('new-collection-dialog'); document.querySelector('.wm-dialog .wm-btn')?.click(); await sleep(200);
  // App screens
  let n = nav(); n[n.length - 3]?.click(); await sleep(400); scan('history');
  n = nav(); n[n.length - 2]?.click(); await sleep(500); scan('models');
  n = nav(); n[n.length - 1]?.click(); await sleep(400);
  const tabs = () => [...document.querySelectorAll('main nav a')];
  for (const [i, name] of ['general', 'privacy', 'shortcuts', 'agents', 'about'].entries()) {
    tabs()[i]?.click(); await sleep(300);
    if (name === 'agents') { document.querySelector('main button.wm-switch')?.click(); await sleep(300); }
    scan('settings-' + name);
  }
  tabs()[1]?.click(); await sleep(200);
  [...document.querySelectorAll('main .wm-btn--danger')].pop()?.click(); await sleep(250); scan('settings-wipe-dialog');
  return out;
}
