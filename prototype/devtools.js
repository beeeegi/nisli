(() => {
  'use strict';

  const HOST = 'acme-shop.test';
  const $ = (s, r = document) => r.querySelector(s);
  const $$ = (s, r = document) => [...r.querySelectorAll(s)];
  const h = s => String(s == null ? '' : s).replace(/[&<>"]/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[c]));
  const lu = n => `<svg class="ico" viewBox="0 0 24 24" aria-hidden="true">${(window.NISLI_ICONS || {})[n] || ''}</svg>`;
  const kb = n => (n < 1024 ? `${n} B` : `${(n / 1024).toFixed(1)} KB`);
  const b64u = s => btoa(unescape(encodeURIComponent(s))).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
  const clone = o => JSON.parse(JSON.stringify(o));

  let N = null;

  const GROUPS = [
    ['Inspect', [['elements', 'Elements', 'code-xml'], ['console', 'Console', 'square-terminal'], ['sources', 'Sources', 'file-code'], ['storage', 'Storage', 'database']]],
    ['Traffic', [['network', 'Network', 'activity'], ['forge', 'Forge', 'hammer'], ['tap', 'Tap', 'radio-tower'], ['endpoints', 'Endpoints', 'route'], ['proxy', 'Proxy', 'globe-lock']]],
    ['Hunt', [['xray', 'X-ray', 'scan-line'], ['secrets', 'Secrets', 'key-round'], ['sinks', 'Sinks', 'syringe'], ['stack', 'Stack', 'boxes'], ['jars', 'Jars', 'users']]],
    ['Notes', [['decoder', 'Decoder', 'binary'], ['notes', 'Notes', 'notebook-pen']]],
  ];
  const VIEWS = Object.fromEntries(GROUPS.flatMap(g => g[1].map(v => [v[0], { id: v[0], name: v[1], icon: v[2], group: g[0] }])));
  const DEMO_ONLY = new Set(['network', 'forge', 'tap', 'endpoints', 'secrets', 'sinks', 'jars', 'sources', 'storage']);

  const BLURB = {
    elements: 'The page’s building blocks (its HTML) and how each one is styled. Hover a line to highlight it on the page.',
    console: 'Messages, warnings and errors the page’s code printed while it ran.',
    sources: 'The site’s own code. Click a line number to pause there, then step through it.',
    storage: 'Cookies and saved data this site keeps in your browser. You can edit any value.',
    network: 'Everything the page downloaded or sent. Red rows failed. Click a row to see its headers, cookies and response.',
    forge: 'Catch a request mid-flight, change anything in it, and send it again — like a lab for testing a site’s rules.',
    tap: 'Live background messages the page is exchanging (WebSocket + postMessage). You can resend or edit them.',
    endpoints: 'Every behind-the-scenes address the site talks to. Rows in amber exist in the code but were never actually called.',
    proxy: 'Route one tab (or a whole workspace) through Burp, ZAP or Tor while everything else browses normally.',
    xray: 'A plain-English safety report card for this site. Each finding says what’s wrong and why it matters.',
    secrets: 'Passwords, API keys and tokens accidentally left inside the site’s code or responses.',
    sinks: 'Places where text you type could end up running as code on the page (cross-site scripting). Try the search box.',
    stack: 'What this site is built with — detected from its code, no lookups sent anywhere.',
    jars: 'Each jar is a separate login. Switch between them to check whether one user can reach another user’s data.',
    decoder: 'Paste or select any scrambled text — Base64, a JWT, hex, URL encoding — and turn it back into something readable.',
    notes: 'Everything you’ve pinned while poking around, ready to export as a tidy report.',
  };

  const JARS = [
    { id: 'alice', name: 'Alice', role: 'customer', uid: 1042, h: 200 },
    { id: 'bob', name: 'Bob', role: 'customer', uid: 1077, h: 28 },
    { id: 'dana', name: 'Dana', role: 'staff', uid: 7, h: 300 },
    { id: 'guest', name: 'Guest', role: 'signed out', uid: 0, h: 220 },
  ];
  const ORDERS = {
    10442: { owner: 1042, name: 'Alice', items: ['Trail mug', 'Wool socks'], total: 38.5, address: '12 Demo Street' },
    10443: { owner: 1077, name: 'Bob', items: ['Desk lamp'], total: 54, address: '9 Sample Road' },
    10450: { owner: 7, name: 'Dana', items: ['Gift card'], total: 25, address: '1 Office Park' },
  };
  const PRODUCTS = [
    { sku: 'A-12', name: 'Trail mug', price: 14.5, h: 24 },
    { sku: 'B-07', name: 'Wool socks', price: 24, h: 200 },
    { sku: 'C-31', name: 'Desk lamp', price: 54, h: 48 },
    { sku: 'D-02', name: 'Notebook', price: 9, h: 140 },
    { sku: 'E-19', name: 'Water bottle', price: 19, h: 180 },
    { sku: 'F-44', name: 'Canvas tote', price: 16, h: 32 },
  ];

  const jarOf = t => JARS.find(j => j.id === ((t && t.jar) || st.wsJar[wsKey()] || 'alice')) || JARS[0];
  const wsKey = () => (N ? N.sp().name : 'Build');
  const token = j =>
    j.uid
      ? `${b64u(JSON.stringify({ alg: 'HS256', typ: 'JWT' }))}.${b64u(JSON.stringify({ sub: String(j.uid), name: `demo-${j.id}`, role: j.role, iat: 1763500000, exp: 1763586400 }))}.DEMO-SIGNATURE-NOT-VALID`
      : '';

  const st = {
    open: false,
    view: 'elements',
    dock: 'right',
    float: false,
    fx: 120,
    fy: 120,
    nets: new Map(),
    sel: {},
    wsJar: {},
    proxy: {},
    proxyScope: 'tab',
    catching: false,
    queue: [],
    forge: null,
    sent: [],
    rules: [{ on: false, where: 'header', match: 'X-Role: customer', put: 'X-Role: staff' }],
    xhrBp: { on: false, match: '/api/v2/cart' },
    domBp: { on: false, match: '#cart-count' },
    paused: null,
    tracer: true,
    sinks: [],
    frames: [],
    notes: [],
    con: [],
    seenSecrets: 0,
    scanned: new Set(),
    seq: 0,
    pageEl: null,
    tick: 0,
  };

  function tabNow() {
    return N ? N.active() : null;
  }
  function isDemo(t) {
    return !!t && t.host === HOST;
  }
  function netOf(t) {
    if (!t) return [];
    if (!st.nets.has(t.id)) st.nets.set(t.id, []);
    return st.nets.get(t.id);
  }

  function docHeaders(j) {
    return {
      'content-type': 'text/html; charset=utf-8',
      server: 'nginx/1.18.0',
      'x-powered-by': 'Express',
      'content-security-policy': "default-src 'self'; script-src 'self' 'unsafe-inline' cdn-demo.test; img-src * data:",
      'set-cookie': `session=demo-sess-${j.id}-0000; Path=/; Secure; SameSite=Lax`,
      'cache-control': 'no-cache',
      'x-content-type-options': 'nosniff',
    };
  }

  function respond(r, j) {
    const p = r.path.split('?')[0];
    const q = new URLSearchParams(r.path.split('?')[1] || '');
    const auth = (r.rq.authorization || r.rq.Authorization || '').replace(/^Bearer\s+/, '');
    let who = j;
    if (auth) {
      try {
        const sub = JSON.parse(decodeURIComponent(escape(atob(auth.split('.')[1].replace(/-/g, '+').replace(/_/g, '/')))));
        who = JARS.find(x => String(x.uid) === sub.sub) || j;
      } catch (e) {
        who = JARS[3];
      }
    } else if (!/^\/(static|$)/.test(p) && p !== '/') who = JARS[3];
    const api = { 'content-type': 'application/json', 'access-control-allow-origin': r.rq.origin || `https://${HOST}`, 'access-control-allow-credentials': 'true', server: 'nginx/1.18.0', 'x-powered-by': 'Express' };
    const json = (code, o, extra) => ({ st: code, rs: { ...api, ...extra }, res: JSON.stringify(o, null, 2) });
    if (p === '/api/v2/me') return who.uid ? json(200, { id: who.uid, name: who.name, role: who.role, email: `${who.id}@demo.test` }) : json(401, { error: 'sign in first' });
    const om = p.match(/^\/api\/v2\/orders\/(\d+)$/);
    if (om) {
      if (!who.uid) return json(401, { error: 'sign in first' });
      const o = ORDERS[om[1]];
      return o ? json(200, { id: Number(om[1]), ...o }) : json(404, { error: 'no such order' });
    }
    if (p === '/api/v2/products') {
      const term = (q.get('q') || '').toLowerCase();
      return json(200, { results: PRODUCTS.filter(x => !term || x.name.toLowerCase().includes(term)).map(({ sku, name, price }) => ({ sku, name, price })) });
    }
    if (p === '/api/v2/cart') {
      if (!who.uid) return json(401, { error: 'sign in first' });
      let b = {};
      try {
        b = JSON.parse(r.body || '{}');
      } catch (e) {
        return json(400, { error: 'bad json' });
      }
      const pr = PRODUCTS.find(x => x.sku === b.sku);
      return json(200, { ok: true, sku: b.sku, qty: b.qty || 1, charged: b.price != null ? b.price : pr ? pr.price : 0, note: b.price != null && pr && b.price !== pr.price ? 'price taken from the request' : undefined });
    }
    if (p === '/api/v2/notifications') return json(200, { unread: (st.tick % 4) + 1 });
    if (p === '/api/v2/admin/users') return who.role === 'staff' || (r.rq['x-role'] || r.rq['X-Role']) === 'staff' ? json(200, { users: JARS.filter(x => x.uid).map(x => ({ id: x.uid, name: x.name, role: x.role })) }) : json(403, { error: 'staff only' });
    if (p === '/api/v2/login') return json(200, { ok: true, token: '(demo token)' });
    if (p === '/graphql') return json(200, { data: { __typename: 'Query', viewer: { id: who.uid } } });
    return json(404, { error: 'not found' });
  }

  function mk(o) {
    const url = o.url || `https://${HOST}${o.path}`;
    const u = new URL(url.replace(/^wss:/, 'https:'));
    const r = {
      id: ++st.seq,
      m: o.m || 'GET',
      url,
      host: u.host,
      path: u.pathname + u.search,
      type: o.type || 'xhr',
      st: o.st || 200,
      size: o.size || 0,
      t: o.t || 0,
      dur: o.dur || 40,
      rq: o.rq || {},
      rs: o.rs || {},
      body: o.body || '',
      res: o.res || '',
      init: o.init || 'app.4f2a.js',
      third: u.host !== HOST,
      at: Date.now(),
    };
    return r;
  }

  function api(m, path, j, extra = {}) {
    const rq = { accept: 'application/json', origin: `https://${HOST}`, cookie: `session=demo-sess-${j.id}-0000; cart_id=c-${j.uid || 0}`, ...(j.uid ? { authorization: `Bearer ${token(j)}` } : {}), ...(m !== 'GET' ? { 'content-type': 'application/json', 'x-csrf-token': 'demo-csrf-0000' } : {}), ...(extra.rq || {}) };
    const r = mk({ m, path, rq, body: extra.body || '', t: extra.t || 0, dur: extra.dur || 30 + Math.round(Math.random() * 90), init: extra.init || 'client.ts:22' });
    const out = respond(r, j);
    r.st = out.st;
    r.rs = out.rs;
    r.res = out.res;
    r.size = out.res.length + 180;
    return r;
  }

  function boot(t) {
    const j = jarOf(t);
    const list = [
      mk({ path: '/', type: 'doc', size: 14530, dur: 120, rs: docHeaders(j), rq: { accept: 'text/html', cookie: `session=demo-sess-${j.id}-0000` }, res: '<!doctype html>\n<html lang="en">\n<head>\n  <title>Acme Shop</title>\n  <script src="/static/js/vendor.9c1e.js"></script>\n  <script src="/static/js/app.4f2a.js"></script>\n</head>\n…', init: 'Navigation' }),
      mk({ path: '/static/css/site.css', type: 'css', size: 18820, t: 128, dur: 36, rs: { 'content-type': 'text/css' }, init: '(index)' }),
      mk({ path: '/static/js/vendor.9c1e.js', type: 'js', size: 88210, t: 130, dur: 92, rs: { 'content-type': 'application/javascript' }, init: '(index)' }),
      mk({ path: '/static/js/app.4f2a.js', type: 'js', size: 41630, t: 132, dur: 70, rs: { 'content-type': 'application/javascript', sourcemap: '/static/js/app.4f2a.js.map' }, init: '(index)' }),
      mk({ url: 'http://img.acme-cdn.test/hero.jpg', type: 'img', size: 64000, t: 210, dur: 140, rs: { 'content-type': 'image/jpeg' }, init: '(index)' }),
      mk({ url: 'https://cdn-demo.test/fonts/inter.woff2', type: 'font', size: 23400, t: 214, dur: 60, rs: { 'content-type': 'font/woff2' }, init: 'site.css' }),
      api('GET', '/api/v2/me', j, { t: 260 }),
      api('GET', '/api/v2/products?cat=featured', j, { t: 262 }),
      api('GET', '/api/v2/admin/users', j, { t: 270, init: 'client.ts:31' }),
      mk({ url: `wss://${HOST}/live`, type: 'ws', st: 101, size: 0, t: 300, dur: 0, rq: { upgrade: 'websocket', origin: `https://${HOST}` }, rs: { upgrade: 'websocket', connection: 'Upgrade' }, init: 'client.ts:44' }),
      mk({ url: 'https://track.demo-analytics.test/collect?v=2&page=%2F&uid=demo', type: 'img', size: 43, t: 340, dur: 50, rs: { 'content-type': 'image/gif' }, init: 'vendor.9c1e.js' }),
      mk({ url: 'https://pixel.demo-ads.test/p.gif?ev=view', type: 'img', size: 43, t: 352, dur: 66, rs: { 'content-type': 'image/gif' }, init: 'vendor.9c1e.js' }),
      api('GET', '/api/v2/notifications', j, { t: 400 }),
      mk({ path: '/static/js/app.4f2a.js.map', type: 'js', size: 120400, t: 520, dur: 80, rs: { 'content-type': 'application/json' }, init: 'Nisli source-map check' }),
    ];
    st.nets.set(t.id, list);
    st.frames = [
      { id: 1, dir: 'in', ch: 'ws', at: Date.now() - 6000, data: '{"type":"hello","server":"live-1"}' },
      { id: 2, dir: 'out', ch: 'ws', at: Date.now() - 5800, data: `{"type":"auth","token":"${token(j).slice(0, 24)}…"}` },
      { id: 3, dir: 'in', ch: 'ws', at: Date.now() - 4000, data: '{"type":"stock","sku":"A-12","left":3}' },
      { id: 4, dir: 'in', ch: 'pm', at: Date.now() - 3000, from: 'https://pay.demo-checkout.test', data: '{"type":"ready","widget":"card-form"}', flag: 'The page accepts this message without checking where it came from' },
    ];
    st.sinks = [];
    st.con = [
      { k: 'i', t: '[app] Acme Shop v4.2.0 booted', src: 'app.4f2a.js:3' },
      { k: 'w', t: "Content-Security-Policy allows 'unsafe-inline' for scripts, so inline script blocks run", src: 'Nisli' },
      { k: 'e', t: 'GET https://acme-shop.test/api/v2/admin/users 403 (Forbidden)', src: 'client.ts:31' },
      { k: 'w', t: 'Insecure image loaded on a secure page: http://img.acme-cdn.test/hero.jpg', src: 'Nisli' },
      { k: 'i', t: '[live] connected to wss://acme-shop.test/live', src: 'client.ts:44' },
    ];
    st.scanned.delete(t.id);
  }

  function push(t, r) {
    netOf(t).push(r);
    r.fresh = true;
    if (st.open && st.view === 'network' && tabNow() === t) D.paint();
    else if (st.open) rail();
  }

  function fire(t, m, path, body) {
    const j = jarOf(t);
    const r = api(m, path, j, { body: body ? JSON.stringify(body) : '', t: Date.now() - (netOf(t)[0] ? netOf(t)[0].at : Date.now()) });
    if (st.xhrBp.on && st.xhrBp.match && path.includes(st.xhrBp.match)) {
      return new Promise(res => pause({ t, r, why: `fetch to a URL containing "${st.xhrBp.match}"`, file: 'src/api/client.ts', line: 22, stack: [['post', 'client.ts:22'], ['addToCart', 'search.tsx:31'], ['onClick', 'search.tsx:40']], done: () => res(finish(t, r)) }));
    }
    if (st.catching) {
      return new Promise(res => {
        st.queue.push({ id: r.id, t, r, res });
        flagTesting();
        open('forge');
        D.toast(`Forge caught ${m} ${path.split('?')[0]}`);
      });
    }
    return Promise.resolve(finish(t, r));
  }

  function finish(t, r) {
    const j = jarOf(t);
    applyRules(r);
    const out = respond(r, j);
    r.st = out.st;
    r.rs = out.rs;
    r.res = out.res;
    r.size = out.res.length + 180;
    push(t, r);
    return r;
  }

  function applyRules(r) {
    for (const rule of st.rules) {
      if (!rule.on || !rule.match) continue;
      if (rule.where === 'header') {
        const [k, v] = rule.match.split(/:\s*/);
        const [k2, v2] = rule.put.split(/:\s*/);
        const key = Object.keys(r.rq).find(x => x.toLowerCase() === (k || '').toLowerCase());
        if (key && (!v || r.rq[key] === v)) {
          delete r.rq[key];
          r.rq[(k2 || key).toLowerCase()] = v2 || '';
        } else if (!key && k2 && !v) r.rq[k2.toLowerCase()] = v2 || '';
        else if (!key && k2 && k && k.toLowerCase() === k2.toLowerCase()) r.rq[k2.toLowerCase()] = v2 || '';
      } else if (r.body && r.body.includes(rule.match)) r.body = r.body.split(rule.match).join(rule.put);
    }
  }

  function pause(p) {
    st.paused = p;
    st.paused.step = 0;
    open('sources');
    D.openFile(p.file, p.line);
    const surf = surface();
    if (surf && !$('.pg-paused', surf)) {
      const n = document.createElement('div');
      n.className = 'pg-paused';
      n.innerHTML = `<span>Paused in the debugger <button class="dv-b solid" type="button" data-dv="resume">${lu('play')}Resume</button></span>`;
      surf.append(n);
    }
  }

  function resume() {
    const p = st.paused;
    if (!p) return;
    st.paused = null;
    const surf = surface();
    const ov = surf && $('.pg-paused', surf);
    if (ov) ov.remove();
    if (p.done) p.done();
    D.paint();
  }

  function flagTesting() {
    if (!N) return;
    for (const w of [N.sp()]) {
      for (const t of w.tabs) {
        const px = st.proxy[t.id] || (st.proxyScope === 'workspace' ? st.proxy['ws:' + w.name] : null);
        const pxOn = !!(st.proxy[t.id] && st.proxy[t.id] !== 'direct') || !!(st.proxy['ws:' + w.name] && st.proxy['ws:' + w.name] !== 'direct');
        t.testing = pxOn || (isDemo(t) && (st.catching || st.queue.some(q => q.t === t)));
        void px;
      }
    }
    N.render();
  }

  function surface() {
    if (!N) return null;
    const w = N.sp();
    const slot = w.focus === 'b' && w.b ? 'b' : 'a';
    return $('.surface', N.panes[slot]);
  }

  function pageRoot() {
    const s = surface();
    return s ? $('.page > .pg', s) : null;
  }

  function shopRoot() {
    const p = pageRoot();
    return p ? $('.shop', p) : null;
  }

  function page(n, t) {
    if (!st.nets.has(t.id) || t._bootRev !== t.rev) {
      t._bootRev = t.rev;
      boot(t);
    }
    const j = jarOf(t);
    const q = t._q || '';
    const list = PRODUCTS.filter(p => !q || p.name.toLowerCase().includes(q.toLowerCase()));
    n.innerHTML = `<div class="shop" data-jar="${j.id}">
<header class="s-top"><b class="s-logo">acme</b><nav><a data-s="home">Shop</a><a data-s="deals">Deals</a><a data-s="orders">My orders</a><a data-s="help">Help</a></nav><form class="s-search" role="search" data-s="search"><input name="q" type="search" placeholder="Search products" value="${h(q)}" autocomplete="off"><button type="submit">Search</button></form><span class="s-user" id="s-user">${j.uid ? `Signed in as <b>${h(j.name)}</b>` : 'Not signed in'} · Cart <b id="cart-count">${t._cart || 0}</b></span></header>
<section class="s-hero"><h1>Autumn goods, small prices</h1><p>A fictional shop for trying Nisli's security tools.<span class="s-demo">DEMO SITE</span></p></section>
<p class="s-res" id="s-results">${q ? `Results for ${h(q)} (${list.length})` : 'Featured'}</p>
<div class="s-grid">${list.map(p => `<article class="s-card" data-sku="${p.sku}"><div class="s-img" style="--h:${p.h}"></div><h3>${h(p.name)}</h3><div class="s-price">$${p.price.toFixed(2)}</div><button type="button" data-s="add" data-sku="${p.sku}">Add to cart</button></article>`).join('')}</div>
<form class="s-login" action="/api/v2/login" method="post" data-s="login"><h2>Sign in</h2><label>Email<input name="email" type="email" autocomplete="username" value="${j.uid ? h(j.id + '@demo.test') : ''}"></label><label>Password<input name="password" type="password" autocomplete="off"></label><button type="submit">Sign in</button><input type="hidden" name="csrf" value="demo-csrf-0000"><input type="hidden" name="role" value="customer"><div class="s-hidden">hidden · csrf = demo-csrf-0000</div><div class="s-hidden">hidden · role = customer</div></form>
<footer class="s-foot">acme-shop.test is made up for this preview. Nothing here talks to a real server.</footer>
</div>`;
    n.addEventListener('submit', e => {
      e.preventDefault();
      const f = e.target.closest('form');
      if (f.dataset.s === 'search') {
        const v = f.q.value;
        fire(t, 'GET', `/api/v2/products?q=${encodeURIComponent(v)}`).then(() => {
          t._q = v;
          if (st.tracer) traceSink(t, v);
          t.rev = t.rev;
          const res = $('#s-results', n);
          const shown = PRODUCTS.filter(p => !v || p.name.toLowerCase().includes(v.toLowerCase()));
          res.textContent = v ? `Results for ${v} (${shown.length})` : 'Featured';
          $('.s-grid', n).innerHTML = shown.map(p => `<article class="s-card" data-sku="${p.sku}"><div class="s-img" style="--h:${p.h}"></div><h3>${h(p.name)}</h3><div class="s-price">$${p.price.toFixed(2)}</div><button type="button" data-s="add" data-sku="${p.sku}">Add to cart</button></article>`).join('');
          if (st.open && st.view === 'elements') D.paint();
        });
      } else if (f.dataset.s === 'login') {
        fire(t, 'POST', '/api/v2/login', { email: f.email.value, password: f.password.value ? '••••••' : '', csrf: 'demo-csrf-0000', role: 'customer' });
      }
    });
    n.addEventListener('click', e => {
      const a = e.target.closest('[data-s]');
      if (!a) return;
      if (a.dataset.s === 'add') {
        const p = PRODUCTS.find(x => x.sku === a.dataset.sku);
        fire(t, 'POST', '/api/v2/cart', { sku: p.sku, qty: 1, price: p.price }).then(r => {
          if (r.st !== 200) return;
          t._cart = (t._cart || 0) + 1;
          const c = $('#cart-count', n);
          if (c) {
            c.textContent = t._cart;
            if (st.domBp.on && st.domBp.match === '#cart-count') pause({ t, why: 'a change inside #cart-count', file: 'src/pages/search.tsx', line: 33, stack: [['updateBadge', 'search.tsx:33'], ['addToCart', 'search.tsx:31']] });
          }
        });
      } else if (a.dataset.s === 'orders') {
        fire(t, 'GET', '/api/v2/orders/10442');
      }
    });
  }

  function traceSink(t, v) {
    st.sinks.unshift({ id: ++st.seq, at: Date.now(), source: 'location.search → q', sink: 'element.innerHTML', where: 'src/pages/search.tsx:14', value: v, canary: v.includes('nisli') && /[<>"']/.test(v) ? 'raw' : v.includes('nisli') ? 'text' : '', t });
    st.sinks = st.sinks.slice(0, 30);
    if (st.open) D.paint();
  }

  function grade(t) {
    if (!t || !t.url || t.host === 'nisli') return null;
    if (isDemo(t)) return 'C';
    const fixed = { 'github.com': 'A', 'google.com': 'A', 'developer.mozilla.org': 'A', 'docs.rs': 'B', 'crates.io': 'A', 'youtube.com': 'B', 'twitch.tv': 'B', 'discord.com': 'A', 'reddit.com': 'B', 'x.com': 'B', 'localhost:5173': 'D', 'accounts.example.com': 'B', 'steamcommunity.com': 'C', 'buff.163.com': 'C', 'csfloat.com': 'B' };
    if (fixed[t.host]) return fixed[t.host];
    const g = 'ABBBC';
    return g[(N ? N.hash(t.host) : 3) % g.length];
  }

  function omni(cur) {
    const b = $('#omXr');
    if (!b) return;
    const g = N && N.S.cfg.xray_grade ? grade(cur) : null;
    b.hidden = !g;
    if (g) {
      b.textContent = g;
      b.className = `om-xr g-${g.toLowerCase()}`;
      b.title = `X-ray grade ${g}. Click for details`;
    }
    const d = $('#devBtn');
    if (d) d.classList.toggle('on', st.open);
  }

  const dev = document.createElement('aside');
  dev.className = 'dev';
  dev.id = 'dev';
  dev.setAttribute('aria-label', 'Nisli DevTools');
  dev.innerHTML = `<div class="dv-grip"></div><nav class="dv-rail" aria-label="Panels"></nav><header class="dv-head"></header><div class="dv-body"></div>`;
  const tip = document.createElement('div');
  tip.className = 'dv-tip';
  let built = false;

  function rail() {
    const t = tabNow();
    const nr = $('.dv-rail', dev);
    const secrets = isDemo(t) ? D.secretList(t).length : 0;
    const findings = isDemo(t) ? D.xrayFindings(t).filter(f => f.sev === 'h').length : 0;
    if (!nr.firstChild) {
      nr.innerHTML = GROUPS.map(([g, vs]) => `<small>${g}</small>${vs.map(([id, name, ic]) => `<button type="button" class="dv-ico" data-view="${id}">${lu(ic)}<span class="lbl">${name}</span><span class="n${id === 'notes' ? ' m' : ''}" hidden></span></button>`).join('')}`).join('');
    }
    $$('.dv-ico', nr).forEach(b => {
      const id = b.dataset.view;
      const n = id === 'secrets' ? secrets : id === 'xray' ? findings : id === 'forge' ? st.queue.length : id === 'notes' ? st.notes.length : 0;
      b.classList.toggle('on', st.view === id);
      if (id === 'secrets' && st.pulse) {
        b.classList.remove('pulse');
        void b.offsetWidth;
        b.classList.add('pulse');
      }
      const c = $('.n', b);
      c.hidden = !n;
      if (n && c.textContent !== String(n)) c.textContent = n;
    });
    st.pulse = false;
  }

  function head() {
    const t = tabNow();
    const v = VIEWS[st.view];
    const testing = t && t.testing;
    const why = BLURB[st.view] ? `<span class="dv-why" tabindex="0" aria-label="What is this?">${lu('info')}<span class="pop" role="tooltip">${BLURB[st.view]}</span></span>` : '';
    const hd = $('.dv-head', dev);
    const html = `<h2>${v.name}</h2>${why}<span class="host">${h(t && t.url ? (t.host === 'nisli' ? 'nisli://settings' : t.host) : 'New tab')}</span>${testing ? '<span class="dv-badge" title="Forge or a proxy is active on this tab">Testing</span>' : ''}<span class="sp"></span><button class="dv-b" type="button" data-dv="pick" title="Pick an element   Ctrl Shift C">${lu('mouse-pointer-click')}</button><button class="dv-b" type="button" data-dv="dock" title="${st.dock === 'right' ? 'Dock to the bottom' : 'Dock to the right'}">${lu(st.dock === 'right' ? 'panel-bottom' : 'panel-right')}</button><button class="dv-b${st.float ? ' on' : ''}" type="button" data-dv="float" title="${st.float ? 'Dock it back' : 'Pop out into its own window'}">${lu('external-link')}</button><button class="dv-b" type="button" data-dv="close" title="Close   F12">${lu('x')}</button>`;
    if (hd.dataset.html !== html) {
      hd.dataset.html = html;
      hd.innerHTML = html;
    }
  }

  const STAY = ['.dv-detail', '.paused', '.dv-card.drop', '.dec-step', '.pg-paused'];

  function paint(fresh) {
    if (!st.open || !N) return;
    rail();
    head();
    const body = $('.dv-body', dev);
    const t = tabNow();
    const view = D.views[st.view];
    const keep = body.firstElementChild && body.firstElementChild.dataset.v === st.view;
    const scrolls = keep ? $$('.dv-scroll, .dv-con, .dv-tree', body).map(n => n.scrollTop) : [];
    const box = document.createElement('div');
    box.className = 'dv-view' + (fresh ? ' in' : '');
    box.dataset.v = st.view;
    if (!t || !t.url) box.innerHTML = `<div class="empty">${lu('scan-search')}<div>Open a site to inspect it.</div><button class="dv-b solid" type="button" data-dv="demo">Open ${HOST}</button></div>`;
    else if (DEMO_ONLY.has(st.view) && !isDemo(t)) box.innerHTML = `<div class="empty">${lu(VIEWS[st.view].icon)}<div>${VIEWS[st.view].name} needs a real engine underneath.<br>In this preview it runs on the demo site.</div><button class="dv-b solid" type="button" data-dv="demo">Open ${HOST}</button></div>`;
    else if (view) view(box, t);
    if (keep) {
      STAY.forEach(s => {
        const n = body.querySelectorAll(s).length;
        [...box.querySelectorAll(s)].slice(0, n).forEach(e => e.classList.add('stay'));
      });
    }
    const focus = document.activeElement && body.contains(document.activeElement) && document.activeElement.dataset.keep;
    const sel = focus ? [document.activeElement.selectionStart, document.activeElement.selectionEnd] : null;
    body.replaceChildren(box);
    if (keep) $$('.dv-scroll, .dv-con, .dv-tree', body).forEach((n, i) => (n.scrollTop = scrolls[i] || 0));
    if (focus) {
      const f = $(`[data-keep="${focus}"]`, body);
      if (f) {
        f.focus();
        if (sel && f.setSelectionRange) f.setSelectionRange(sel[0], sel[1]);
      }
    }
    const w = dev.getBoundingClientRect().width;
    $$('.fg-ed, .dv-src', box).forEach(n => n.classList.toggle('narrow', w < 640));
    if (D.after[st.view]) D.after[st.view](box, t);
  }

  function place() {
    if (!N) return;
    if (dev.parentNode !== N.stage) N.stage.append(dev);
    N.stage.classList.toggle('dev-bottom', st.dock === 'bottom' && !st.float);
    N.stage.classList.toggle('dev-on', st.open && !st.float);
    dev.classList.toggle('float', st.float);
    if (st.float) {
      if (dev.parentNode !== document.body) document.body.append(dev);
      dev.style.left = st.fx + 'px';
      dev.style.top = st.fy + 'px';
    } else {
      dev.style.left = dev.style.top = '';
    }
  }

  function setOpen(on) {
    st.open = on;
    place();
    if (on) {
      dev.classList.remove('open');
      void dev.offsetWidth;
      dev.classList.add('open');
      paint(true);
    } else {
      dev.classList.remove('open');
      hoverOff();
    }
    omni(tabNow());
  }

  function toggle() {
    setOpen(!st.open);
  }

  function open(view) {
    const was = st.view;
    if (view) st.view = view;
    if (!st.open) setOpen(true);
    else paint(was !== st.view);
  }

  const hov = document.createElement('div');
  hov.className = 'dv-hover';
  hov.hidden = true;
  function hoverOn(elm) {
    if (!elm || !elm.getBoundingClientRect) return hoverOff();
    const r = elm.getBoundingClientRect();
    hov.hidden = false;
    Object.assign(hov.style, { left: r.left + 'px', top: r.top + 'px', width: r.width + 'px', height: r.height + 'px' });
  }
  function hoverOff() {
    hov.hidden = true;
  }

  const pk = document.createElement('div');
  pk.className = 'pk';
  pk.innerHTML = '<div class="pk-fog"></div><div class="pk-box"><div class="pk-pad"></div></div><div class="pk-mar"></div><div class="pk-tag"></div><div class="pk-hint">Click an element to inspect it   <kbd>Esc</kbd> to stop</div>';
  const P = { on: false, cur: null, box: [0, 0, 0, 0], goal: [0, 0, 0, 0], raf: 0, rect: null };

  function pick() {
    if (P.on) return stopPick();
    const s = surface();
    if (!s || !pageRoot()) return D.toast('Open a page first');
    P.on = true;
    P.rect = s.getBoundingClientRect();
    Object.assign(pk.style, { inset: 'auto', left: P.rect.left + 'px', top: P.rect.top + 'px', width: P.rect.width + 'px', height: P.rect.height + 'px' });
    P.cur = null;
    P.box = null;
    P.goal = null;
    pk.classList.add('on', 'idle');
    loop();
  }

  function aim() {
    if (!P.on || !P.cur || !P.cur.isConnected) return;
    const hit = P.cur;
    const r = hit.getBoundingClientRect();
    const cs = getComputedStyle(hit);
    const ox = P.rect.left;
    const oy = P.rect.top;
    P.goal = [r.left - ox, r.top - oy, r.width, r.height];
    loop();
    pk.classList.remove('idle');
    $('.pk-pad', pk).style.borderWidth = ['Top', 'Right', 'Bottom', 'Left'].map(k => Math.max(0, parseFloat(cs['padding' + k]) || 0) + 'px').join(' ');
    const m = ['Top', 'Right', 'Bottom', 'Left'].map(k => Math.max(0, parseFloat(cs['margin' + k]) || 0));
    Object.assign($('.pk-mar', pk).style, { left: r.left - ox - m[3] + 'px', top: r.top - oy - m[0] + 'px', width: r.width + m[1] + m[3] + 'px', height: r.height + m[0] + m[2] + 'px', borderWidth: m.map(v => v + 'px').join(' ') });
    const tag = $('.pk-tag', pk);
    const cls = [...hit.classList].slice(0, 2).map(c => '.' + c).join('');
    tag.innerHTML = `<b>${hit.tagName.toLowerCase()}</b>${h(hit.id ? '#' + hit.id : '')}${h(cls)}<i>${Math.round(r.width)} × ${Math.round(r.height)}</i>`;
    const tw = tag.offsetWidth;
    const th = tag.offsetHeight;
    const top = r.top - oy;
    const ty = top - th - 8 >= 6 ? top - th - 8 : Math.min(P.rect.height - th - 6, r.bottom - oy + 8);
    Object.assign(tag.style, { left: Math.round(Math.max(6, Math.min(r.left - ox, P.rect.width - tw - 6))) + 'px', top: Math.round(Math.max(6, ty)) + 'px' });
  }

  function stopPick() {
    P.on = false;
    pk.classList.remove('on');
    cancelAnimationFrame(P.raf);
  }

  function loop() {
    if (P.goal) {
      const [x, y, w, hh] = P.goal.map(Math.round);
      const W = Math.round(P.rect.width);
      const H = Math.round(P.rect.height);
      $('.pk-fog', pk).style.clipPath = `path(evenodd, "M0 0H${W}V${H}H0Z M${x} ${y}h${w}v${hh}h${-w}Z")`;
      Object.assign($('.pk-box', pk).style, { left: x + 'px', top: y + 'px', width: w + 'px', height: hh + 'px' });
    }
  }

  function pickMove(e) {
    if (!P.on) return;
    const root = pageRoot();
    if (!root) return;
    const hit = document.elementsFromPoint(e.clientX, e.clientY).find(n => root.contains(n) && n !== root);
    if (!hit) return;
    P.cur = hit;
    aim();
  }

  function pickClick(e) {
    if (!P.on) return;
    if (!pageRoot() || !pageRoot().contains(e.target)) return;
    e.preventDefault();
    e.stopPropagation();
    const n = P.cur;
    stopPick();
    if (n) {
      D.selectNode(n);
      open('elements');
    }
  }

  function toast(s) {
    if (N) N.toast(s);
  }

  function addNote(item) {
    const t = tabNow();
    st.notes.unshift({ id: ++st.seq, host: t ? t.host : HOST, at: Date.now(), note: '', ...item });
    toast('Pinned to Notes');
    if (st.open) {
      rail();
      const ic = $('[data-view="notes"]', dev);
      if (ic) ic.animate([{ transform: 'scale(1.3)' }, { transform: 'scale(1)' }], { duration: 360 * (N ? N.M() : 1), easing: 'cubic-bezier(.16,1,.3,1)' });
    }
  }

  function copy(text, what) {
    const done = () => toast(`${what} copied`);
    if (navigator.clipboard) navigator.clipboard.writeText(text).then(done, done);
    else done();
  }

  function wire() {
    if (built) return;
    built = true;
    document.body.append(tip, hov, pk);
    dev.addEventListener('click', e => {
      const v = e.target.closest('[data-view]');
      if (v && v.closest('.dv-rail')) return open(v.dataset.view);
      const b = e.target.closest('[data-dv]');
      if (!b) return;
      const a = b.dataset.dv;
      if (a === 'close') setOpen(false);
      else if (a === 'pick') pick();
      else if (a === 'demo') N.go(HOST, 'tab');
      else if (a === 'dock') {
        st.dock = st.dock === 'right' ? 'bottom' : 'right';
        st.float = false;
        place();
        paint(true);
      } else if (a === 'float') {
        st.float = !st.float;
        if (st.float) {
          st.fx = Math.max(20, innerWidth - 880);
          st.fy = 120;
        }
        dev.classList.remove('open');
        place();
        void dev.offsetWidth;
        dev.classList.add('open');
        paint(true);
      } else if (a === 'resume') resume();
      else if (D.acts[a]) D.acts[a](b, e);
    });
    document.addEventListener('click', e => {
      const b = e.target.closest('.pg-paused [data-dv="resume"]');
      if (b) resume();
    });
    $('.dv-grip', dev).addEventListener('pointerdown', e => {
      e.preventDefault();
      N.stage.classList.add('dragging-dev');
      const sr = N.stage.getBoundingClientRect();
      const mv = ev => {
        if (st.dock === 'right') document.documentElement.style.setProperty('--dw', Math.max(320, Math.min(sr.width - 300, sr.right - ev.clientX)) + 'px');
        else document.documentElement.style.setProperty('--dh', Math.max(180, Math.min(sr.height - 160, sr.bottom - ev.clientY)) + 'px');
      };
      const up = () => {
        removeEventListener('pointermove', mv);
        removeEventListener('pointerup', up);
        N.stage.classList.remove('dragging-dev');
        paint();
      };
      addEventListener('pointermove', mv);
      addEventListener('pointerup', up);
    });
    dev.addEventListener('pointerdown', e => {
      if (!st.float || !e.target.closest('.dv-head') || e.target.closest('button')) return;
      const ox = e.clientX - st.fx;
      const oy = e.clientY - st.fy;
      const mv = ev => {
        st.fx = Math.max(0, Math.min(innerWidth - 120, ev.clientX - ox));
        st.fy = Math.max(0, Math.min(innerHeight - 60, ev.clientY - oy));
        dev.style.left = st.fx + 'px';
        dev.style.top = st.fy + 'px';
      };
      const up = () => {
        removeEventListener('pointermove', mv);
        removeEventListener('pointerup', up);
      };
      addEventListener('pointermove', mv);
      addEventListener('pointerup', up);
    });
    addEventListener('pointermove', pickMove, true);
    addEventListener('scroll', aim, true);
    addEventListener('resize', () => {
      if (!P.on) return;
      const s = surface();
      if (!s) return stopPick();
      P.rect = s.getBoundingClientRect();
      Object.assign(pk.style, { left: P.rect.left + 'px', top: P.rect.top + 'px', width: P.rect.width + 'px', height: P.rect.height + 'px' });
      aim();
    });
    addEventListener('click', pickClick, true);
    addEventListener('pointerdown', e => {
      if (P.on && pageRoot() && pageRoot().contains(e.target)) {
        e.preventDefault();
        e.stopPropagation();
      }
    }, true);
    document.addEventListener('mouseup', e => {
      const old = $('.sel-chip');
      if (old && !old.contains(e.target)) old.remove();
      setTimeout(() => {
        const s = getSelection();
        const text = s ? String(s).trim() : '';
        if (!text || text.length < 4 || text.length > 4000) return;
        if (!(dev.contains(e.target) || (pageRoot() && pageRoot().contains(e.target)))) return;
        if (e.target.closest('input, textarea')) return;
        const c = document.createElement('div');
        c.className = 'sel-chip';
        c.innerHTML = `<button class="dv-b" type="button" data-c="dec">${lu('binary')}Decode</button><button class="dv-b" type="button" data-c="pin">${lu('pin')}Pin</button><button class="dv-b" type="button" data-c="copy">${lu('copy')}</button>`;
        c.style.left = Math.min(innerWidth - 220, e.clientX + 8) + 'px';
        c.style.top = Math.max(8, e.clientY - 44) + 'px';
        c.addEventListener('mousedown', ev => ev.preventDefault());
        c.addEventListener('click', ev => {
          const b = ev.target.closest('[data-c]');
          if (!b) return;
          if (b.dataset.c === 'dec') {
            D.decodeText(text);
            open('decoder');
          } else if (b.dataset.c === 'pin') addNote({ sev: 'i', title: 'Selected text', detail: text.slice(0, 400) });
          else copy(text, 'Text');
          c.remove();
        });
        document.body.append(c);
      }, 0);
    });
    addEventListener(
      'keydown',
      e => {
        if (P.on && e.key === 'Escape') {
          e.preventDefault();
          e.stopImmediatePropagation();
          return stopPick();
        }
      },
      true,
    );
    $('#omXr').addEventListener('click', e => {
      e.stopPropagation();
      open('xray');
    });
    $('#devBtn').addEventListener('click', toggle);
    setInterval(liveTick, 4000);
  }

  function liveTick() {
    st.tick++;
    if (!N) return;
    const t = tabNow();
    if (!isDemo(t) || !st.nets.has(t.id) || st.paused) return;
    const j = jarOf(t);
    const base = netOf(t)[0] ? netOf(t)[0].at : Date.now();
    if (st.tick % 2 === 0) {
      const r = api('GET', '/api/v2/notifications', j, { t: Date.now() - base, init: 'client.ts:38' });
      push(t, r);
    } else {
      push(t, mk({ url: `https://track.demo-analytics.test/collect?v=2&ev=heartbeat&n=${st.tick}`, type: 'img', size: 43, t: Date.now() - base, dur: 40 + (st.tick % 5) * 9, rs: { 'content-type': 'image/gif' }, init: 'vendor.9c1e.js' }));
    }
    if (st.tick % 3 === 0) {
      const sku = PRODUCTS[st.tick % PRODUCTS.length].sku;
      st.frames.push({ id: ++st.seq, dir: 'in', ch: 'ws', at: Date.now(), data: JSON.stringify({ type: 'stock', sku, left: (st.tick * 7) % 11 }), fresh: true });
      if (st.frames.length > 60) st.frames.shift();
      if (st.open && st.view === 'tap') paint();
    }
  }

  function sync() {
    if (!N) return;
    wire();
    place();
    const t = tabNow();
    const pg = pageRoot();
    if (st.pageEl !== pg) {
      st.pageEl = pg;
      D.resetTree && D.resetTree();
    }
    if (t && st.lastTab !== t.id) {
      st.lastTab = t.id;
      if (st.open) paint(true);
    } else if (st.open) head();
  }

  function commands() {
    const t = tabNow();
    return [
      [st.open ? 'Close Nisli DevTools' : 'Open Nisli DevTools', N.keyHint('devtools'), toggle],
      ['Pick an element to inspect', N.keyHint('picker'), pick],
      ['Open Forge (catch, edit and resend requests)', N.keyHint('forge'), () => open('forge')],
      t && t.url && t.host !== 'nisli' && ['Run X-ray on this site', '', () => open('xray')],
      ['Open the Decoder', '', () => open('decoder')],
      ['Open the findings notebook', '', () => open('notes')],
      ['Open the demo target acme-shop.test', '', () => N.go(HOST, 'tab')],
    ].filter(Boolean);
  }

  const D = (window.NisliDev = {
    HOST,
    JARS,
    ORDERS,
    PRODUCTS,
    GROUPS,
    VIEWS,
    st,
    views: {},
    after: {},
    acts: {},
    h,
    lu,
    kb,
    $,
    $$,
    clone,
    token,
    jarOf,
    wsKey,
    netOf,
    isDemo,
    tabNow,
    respond,
    mk,
    api,
    fire,
    finish,
    applyRules,
    pause,
    resume,
    flagTesting,
    surface,
    pageRoot,
    shopRoot,
    grade,
    omni,
    page,
    sync,
    commands,
    toggle,
    open,
    pick,
    paint: () => paint(false),
    repaint: () => paint(false),
    hoverOn,
    hoverOff,
    addNote,
    copy,
    toast,
    push,
    traceSink,
    dev,
    attach(api) {
      N = api;
      D.N = api;
    },
    scenes: {},
  });

  const sceneTab = () => {
    const w = N.sp();
    const t = w.tabs.find(x => x.host === HOST);
    if (t) N.show(t.id);
    return t;
  };
  D.scenes = {
    dev: () => (sceneTab(), open('elements')),
    pick: () => {
      sceneTab();
      setTimeout(() => {
        pick();
        const b = $('.s-card button', pageRoot());
        if (b) {
          const r = b.getBoundingClientRect();
          pickMove({ clientX: r.left + 20, clientY: r.top + 10 });
        }
      }, 400);
    },
    xray: () => (sceneTab(), open('xray')),
    forge: () => {
      const t = sceneTab();
      open('network');
      st.catching = true;
      setTimeout(() => $('.s-card button', pageRoot()) && $('.s-card button', pageRoot()).click(), 500);
      void t;
    },
    net: () => (sceneTab(), open('network')),
    secrets: () => (sceneTab(), open('secrets')),
    jars: () => (sceneTab(), open('jars')),
    decoder: () => (sceneTab(), D.decodeText(token(JARS[0])), open('decoder')),
    endpoints: () => (sceneTab(), open('endpoints')),
    sources: () => (sceneTab(), open('sources')),
    dbottom: () => {
      sceneTab();
      st.dock = 'bottom';
      open('network');
    },
    dfloat: () => {
      sceneTab();
      st.float = true;
      st.fx = 200;
      st.fy = 140;
      open('stack');
    },
  };
})();
