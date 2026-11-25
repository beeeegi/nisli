(() => {
  'use strict';

  const D = window.NisliDev;
  const { h, lu, kb, $, $$, st, HOST, JARS, ORDERS } = D;
  const M = () => (D.N ? D.N.M() : 1);
  const OUT = 'cubic-bezier(.16,1,.3,1)';
  const ago = t => {
    const s = Math.max(0, Math.round((Date.now() - t) / 1000));
    return s < 60 ? `${s}s ago` : `${Math.round(s / 60)}m ago`;
  };
  const pretty = s => {
    try {
      return JSON.stringify(JSON.parse(s), null, 2);
    } catch (e) {
      return s;
    }
  };
  const tabsHTML = (list, cur, act) => `<div class="dv-tabs">${list.map(([id, name]) => `<button type="button" class="dv-tab${id === cur ? ' on' : ''}" data-dv="${act}" data-k="${id}">${name}</button>`).join('')}</div>`;
  const sev = s => `<span class="sev ${s}">${{ h: 'High', m: 'Medium', l: 'Low', i: 'Info', ok: 'Pass' }[s] || s}</span>`;
  const tog = (on, act, label) => `<button type="button" class="tog small" role="switch" aria-checked="${!!on}" data-dv="${act}" aria-label="${h(label)}"></button>`;

  const FILES = {
    'static/js/app.4f2a.js': [
      '/*! acme-shop v4.2.0 */',
      '(()=>{"use strict";',
      'console.log("[app] Acme Shop v4.2.0 booted");',
      'const C={api:"/api/v2",live:"wss://acme-shop.test/live",csrf:"demo-csrf-0000",staging:"https://staging-db.acme.internal:5432",cloudKey:"DEMO_CLOUD_KEY_0000_NOT_REAL",payKey:"demo_secret_key_NOT_REAL_000"};',
      'let t=localStorage.getItem("auth_token")||"";',
      'const H=(e={})=>({accept:"application/json",authorization:`Bearer ${t}`,"x-csrf-token":C.csrf,...e});',
      'async function P(e,n){return(await fetch(C.api+e,{method:"POST",headers:H({"content-type":"application/json"}),body:JSON.stringify(n),credentials:"include"})).json()}',
      'async function G(e){return(await fetch(C.api+e,{headers:H(),credentials:"include"})).json()}',
      'const S=()=>G("/admin/users"),X=()=>P("/admin/export",{format:"csv"}),D=()=>fetch("/api/internal/debug?verbose=1");',
      'function R(e){G(`/products?q=${encodeURIComponent(e)}`).then(n=>{document.getElementById("s-results").innerHTML=`Results for ${e} (${n.results.length})`})}',
      'window.addEventListener("message",e=>{e.data.type==="ready"&&M(e.data)});',
      'const W=new WebSocket(C.live);W.onopen=()=>W.send(JSON.stringify({type:"auth",token:t}));',
      'S();setInterval(()=>G("/notifications"),4e3);',
      '})();',
      '//# sourceMappingURL=app.4f2a.js.map',
    ],
    'static/js/vendor.9c1e.js': [
      '/*! jQuery v3.4.1 | (c) OpenJS Foundation and other contributors | jquery.org/license */',
      '!function(e,t){"use strict";"object"==typeof module?module.exports=t(e):t(e)}(window,function(e){ /* … */ });',
      '/*! react v18.2.0 production */',
      '!function(){ /* … */ }();',
      '/*! demo-analytics.js 2.1 */',
      '(function(w){w.dTrack=function(ev){new Image().src="https://track.demo-analytics.test/collect?v=2&ev="+ev}})(window);',
    ],
    'static/css/site.css': [
      ':root { --brand: #c2410c; --ink: #1f2328; }',
      'body { margin: 0; font: 14px/1.5 system-ui, sans-serif; }',
      '.s-top { display: flex; height: 58px; }',
      '.s-card button:hover { background: var(--brand); }',
      "@font-face { font-family: Inter; src: url(https://cdn-demo.test/fonts/inter.woff2); }",
    ],
    'src/config.ts': [
      'export const CONFIG = {',
      "  api: '/api/v2',",
      "  live: 'wss://acme-shop.test/live',",
      "  csrf: 'demo-csrf-0000',",
      "  staging: 'https://staging-db.acme.internal:5432',",
      "  cloudKey: 'DEMO_CLOUD_KEY_0000_NOT_REAL',",
      "  payKey: 'demo_secret_key_NOT_REAL_000',",
      '  flags: { newCheckout: false, debugPanel: false },',
      '};',
    ],
    'src/api/client.ts': [
      "import { CONFIG } from '../config';",
      '',
      'type Json = Record<string, unknown>;',
      '',
      "let token = localStorage.getItem('auth_token') || '';",
      '',
      'export function setToken(t: string) {',
      '  token = t;',
      "  localStorage.setItem('auth_token', t);",
      '}',
      '',
      'function headers(extra: Json = {}) {',
      '  return {',
      "    accept: 'application/json',",
      '    authorization: `Bearer ${token}`,',
      "    'x-csrf-token': CONFIG.csrf,",
      '    ...extra,',
      '  };',
      '}',
      '',
      'export async function post(path: string, body: Json) {',
      "  const res = await fetch(CONFIG.api + path, { method: 'POST', headers: headers({ 'content-type': 'application/json' }), body: JSON.stringify(body), credentials: 'include' });",
      '  return res.json();',
      '}',
      '',
      'export async function get(path: string) {',
      "  const res = await fetch(CONFIG.api + path, { headers: headers(), credentials: 'include' });",
      '  return res.json();',
      '}',
      '',
      "export const isStaff = () => get('/admin/users').then(() => true, () => false);",
      '',
      'export const orders = (id: number) => get(`/orders/${id}`);',
      '',
      "export const exportAll = () => post('/admin/export', { format: 'csv' });",
      '',
      'export function poll(cb: (n: number) => void) {',
      "  setInterval(() => get('/notifications').then(r => cb(r.unread)), 4000);",
      '}',
      '',
      "export const debug = () => fetch('/api/internal/debug?verbose=1');",
      '',
      'export function live(onMsg: (m: Json) => void) {',
      '  const ws = new WebSocket(CONFIG.live);',
      '  ws.onmessage = e => onMsg(JSON.parse(e.data));',
      "  ws.onopen = () => ws.send(JSON.stringify({ type: 'auth', token }));",
      '  return ws;',
      '}',
    ],
    'src/pages/search.tsx': [
      "import { get, post } from '../api/client';",
      '',
      'const params = new URLSearchParams(location.search);',
      "const q = params.get('q') || '';",
      '',
      'export function SearchPage() {',
      "  const title = document.getElementById('s-results')!;",
      "  const grid = document.querySelector('.s-grid')!;",
      '  render(q);',
      '',
      '  async function render(term: string) {',
      '    const data = await get(`/products?q=${encodeURIComponent(term)}`);',
      '    grid.replaceChildren(...data.results.map(card));',
      '    title.innerHTML = `Results for ${term} (${data.results.length})`;',
      '  }',
      '',
      "  window.addEventListener('message', e => {",
      "    if (e.data.type === 'ready') mountCheckout(e.data);",
      '  });',
      '}',
      '',
      'function card(p: { sku: string; name: string; price: number }) {',
      "  const el = document.createElement('article');",
      "  el.className = 's-card';",
      '  el.dataset.sku = p.sku;',
      "  el.append(Object.assign(document.createElement('h3'), { textContent: p.name }));",
      '  return el;',
      '}',
      '',
      'export async function addToCart(sku: string, price: number) {',
      "  const r = await post('/cart', { sku, qty: 1, price });",
      '  if (!r.ok) return;',
      '  updateBadge();',
      '}',
      '',
      'function updateBadge() {',
      "  const c = document.getElementById('cart-count')!;",
      '  c.textContent = String(Number(c.textContent) + 1);',
      '}',
      '',
      "document.addEventListener('click', e => { const b = (e.target as HTMLElement).closest('[data-sku]'); if (b) addToCart(b.dataset.sku!, Number(b.dataset.price)); });",
    ],
  };
  const REC = f => f.startsWith('src/');
  const HOT = { 'static/js/app.4f2a.js': [4, 10, 11], 'src/config.ts': [6, 7], 'src/pages/search.tsx': [14, 17] };

  const TOK = /(\/\/.*$|\/\*.*?\*\/)|(`(?:[^`\\]|\\.)*`|"(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)*')|\b(const|let|var|function|return|async|await|export|import|from|new|if|else|type|true|false|null|of|typeof)\b|\b(\d[\d.e]*)\b|([A-Za-z_$][\w$]*)(?=\()/g;
  const TOKCSS = /(\/\*.*?\*\/)|("(?:[^"\\]|\\.)*")|(@[\w-]+)|(#[0-9a-f]{3,8}\b|\b\d+(?:px|%|em)?\b)|([\w-]+)(?=\s*:)/gi;
  function paintLine(s, css) {
    let out = '';
    let last = 0;
    const re = css ? TOKCSS : TOK;
    re.lastIndex = 0;
    let m;
    while ((m = re.exec(s))) {
      out += h(s.slice(last, m.index));
      const cls = css ? ['c', 's', 'k', 'n', 'a'][m.slice(1).findIndex(Boolean)] : ['c', 's', 'k', 'n', 'f'][m.slice(1).findIndex(Boolean)];
      out += `<span class="tk-${cls}">${h(m[0])}</span>`;
      last = m.index + m[0].length;
      if (m[0].length === 0) re.lastIndex++;
    }
    return out + h(s.slice(last));
  }

  D.secretList = t => {
    const j = D.jarOf(t);
    return [
      { id: 'k1', sev: 'h', kind: 'Cloud access key', value: 'DEMO_CLOUD_KEY_0000_NOT_REAL', file: 'static/js/app.4f2a.js', line: 4, also: 'src/config.ts:6', why: 'Anyone who opens the page can read a key shipped inside JavaScript.' },
      { id: 'k2', sev: 'h', kind: 'Payment secret key', value: 'demo_secret_key_NOT_REAL_000', file: 'static/js/app.4f2a.js', line: 4, also: 'src/config.ts:7', why: 'Secret keys belong on the server. A public bundle is the opposite of safe.' },
      j.uid && { id: 'k3', sev: 'm', kind: 'Session token in localStorage', value: D.token(j), where: 'localStorage › auth_token', why: 'Every script on the page can read localStorage, so one injected script can take the session.' },
      { id: 'k4', sev: 'm', kind: 'Internal hostname', value: 'staging-db.acme.internal:5432', file: 'static/js/app.4f2a.js', line: 4, why: 'Names the private database host and port, a free map of the inside.' },
      { id: 'k5', sev: 'm', kind: 'Source map is public', value: '/static/js/app.4f2a.js.map', file: 'src/config.ts', line: 1, why: 'It hands out the original source, comments and file names included.' },
      { id: 'k6', sev: 'l', kind: 'Client-side feature flags', value: 'flags: { newCheckout: false, debugPanel: false }', file: 'src/config.ts', line: 8, why: 'Hidden features switched off only in the browser can often be switched on by hand.' },
    ].filter(Boolean);
  };

  D.xrayFindings = t => {
    if (!D.isDemo(t)) {
      const g = D.grade(t) || 'A';
      const base = [
        { cat: 'TLS', sev: 'ok', title: 'TLS 1.3 with a valid certificate', detail: 'Certificate valid, chain complete.' },
        { cat: 'Headers', sev: 'ok', title: 'HSTS is on', detail: 'strict-transport-security: max-age=31536000; includeSubDomains' },
        { cat: 'Cookies', sev: 'ok', title: 'Session cookies are HttpOnly and Secure', detail: '' },
      ];
      if (g !== 'A') base.push({ cat: 'CSP', sev: 'm', title: 'Content policy is loose', detail: "script-src allows 'unsafe-inline'", why: 'Injected markup would be allowed to run.' });
      if (g === 'C' || g === 'D') base.push({ cat: 'Headers', sev: 'm', title: 'Can be framed by other sites', detail: 'No frame-ancestors or X-Frame-Options', why: 'Another site could lay invisible buttons over this one.' });
      if (g === 'D') base.push({ cat: 'Mixed', sev: 'h', title: 'Plain HTTP on the page', detail: 'Served without TLS', why: 'Anyone on the network can read and change the page.' });
      return base;
    }
    return [
      { cat: 'Cookies', sev: 'h', title: 'Session cookie can be read by scripts', detail: 'session=… ; Secure; SameSite=Lax  (no HttpOnly)', why: 'One injected script is enough to copy the login out of the browser.', fix: 'Add HttpOnly to the session cookie.', req: '/' },
      { cat: 'CORS', sev: 'h', title: 'Any origin is trusted, with credentials', detail: '/api/v2/me echoes the Origin header back and sends access-control-allow-credentials: true. Checked with a harmless probe origin, no data sent.', why: 'Any website a signed-in user visits could read their account data.', fix: 'Allow a fixed list of origins.', req: '/api/v2/me' },
      { cat: 'CSP', sev: 'm', title: 'Scripts may run inline', detail: "script-src 'self' 'unsafe-inline' cdn-demo.test", why: 'If markup slips onto the page, the browser will run it.', fix: "Drop 'unsafe-inline' and use nonces.", req: '/' },
      { cat: 'Headers', sev: 'm', title: 'No HSTS', detail: 'strict-transport-security is missing', why: 'A first visit on a hostile network can be pushed down to plain HTTP.', fix: 'Send strict-transport-security with a long max-age.', req: '/' },
      { cat: 'Headers', sev: 'm', title: 'Can be framed by other sites', detail: 'No frame-ancestors and no X-Frame-Options', why: 'Another site could lay invisible buttons over this one (clickjacking).', fix: "Add frame-ancestors 'self' to the policy.", req: '/' },
      { cat: 'Mixed', sev: 'm', title: 'Image loaded over plain HTTP', detail: 'http://img.acme-cdn.test/hero.jpg', why: 'The network can swap the image, and the lock no longer means much.', fix: 'Load it over HTTPS.' },
      { cat: 'CSP', sev: 'l', title: 'Images from anywhere', detail: 'img-src * data:', why: 'Makes it easy to leak data out through image requests.', fix: 'List the image hosts you use.' },
      { cat: 'Headers', sev: 'l', title: 'Server versions are shown', detail: 'server: nginx/1.18.0 · x-powered-by: Express', why: 'Tells an attacker which advisories to look up.', fix: 'Hide version strings.', req: '/' },
      { cat: 'Cookies', sev: 'l', title: 'Tracker cookie is SameSite=None', detail: 'demo_track from track.demo-analytics.test', why: 'Lets the tracker follow the user across sites.' },
      { cat: 'TLS', sev: 'ok', title: 'TLS 1.3, certificate valid 61 more days', detail: 'Issuer: Demo Local CA · chain complete' },
    ];
  };

  D.resetTree = () => {
    st.tree = { open: new WeakSet(), sel: null, seeded: false };
  };
  D.resetTree();
  D.selectNode = n => {
    st.tree.sel = n;
    let p = n.parentElement;
    const root = D.pageRoot();
    while (p && root && root.contains(p)) {
      st.tree.open.add(p);
      p = p.parentElement;
    }
    st.tree.flash = n;
  };

  function nodeLine(n) {
    if (n.nodeType === 3) return `<span class="txt">"${h(n.textContent.trim().slice(0, 80))}"</span>`;
    const attrs = [...n.attributes].map(a => ` <span class="tk-a">${h(a.name)}</span>=<span class="tk-s">"${h(a.value.length > 60 ? a.value.slice(0, 60) + '…' : a.value)}"</span>`).join('');
    const tag = n.tagName.toLowerCase();
    const kids = kidsOf(n).length;
    const open = st.tree.open.has(n);
    const warn = n.matches('input[type=hidden]') ? '<span class="warn">hidden field</span>' : n.matches('input[type=password][autocomplete=off]') ? '<span class="warn">autocomplete off</span>' : n.matches('form') ? `<span class="warn">${h((n.getAttribute('method') || 'get').toUpperCase())} ${h(n.getAttribute('action') || '')}</span>` : '';
    return `<span class="txt"><span class="tk-t">&lt;${tag}</span>${attrs}<span class="tk-t">&gt;</span>${kids && !open ? `…<span class="tk-t">&lt;/${tag}&gt;</span>` : ''}</span>${warn}`;
  }
  const kidsOf = n => [...n.childNodes].filter(c => c.nodeType === 1 ? !c.classList.contains('pg-paused') && !c.classList.contains('xr-sweep') : c.nodeType === 3 && c.textContent.trim());

  D.views.elements = (box, t) => {
    const root = D.pageRoot();
    if (!root) return (box.innerHTML = '<div class="empty">Nothing to inspect.</div>');
    const tr = st.tree;
    if (!tr.seeded) {
      tr.seeded = true;
      tr.open.add(root);
      const top = root.firstElementChild;
      if (top) {
        tr.open.add(top);
        [...top.children].slice(0, 1).forEach(c => tr.open.add(c));
      }
    }
    if (!tr.sel || !root.contains(tr.sel)) tr.sel = root.firstElementChild || root;
    const rows = [];
    const nodes = [];
    const walk = (n, d) => {
      const kids = n.nodeType === 1 ? kidsOf(n) : [];
      const i = nodes.push(n) - 1;
      rows.push(`<div class="dv-node${n === tr.sel ? ' sel' : ''}${tr.open.has(n) ? ' open' : ''}${n === tr.flash ? ' flash' : ''}" style="--d:${d}" data-n="${i}"><span class="tw${kids.length ? '' : ' leaf'}" data-tw="${i}">${lu('chevron-right')}</span>${nodeLine(n)}</div>`);
      if (kids.length && tr.open.has(n)) {
        kids.forEach(c => walk(c, d + 1));
        rows.push(`<div class="dv-node" style="--d:${d}" data-n="${i}"><span class="tw leaf"></span><span class="txt"><span class="tk-t">&lt;/${n.tagName.toLowerCase()}&gt;</span></span></div>`);
      }
    };
    walk(root, 0);
    tr.nodes = nodes;
    tr.flash = null;
    const shop = D.shopRoot();
    const side = st.elSide || 'styles';
    box.innerHTML = `<div class="dv-tools"><button class="dv-b" type="button" data-dv="pick" title="Pick an element">${lu('mouse-pointer-click')}</button><label class="dv-find">${lu('search')}<input type="text" placeholder="Find in the page tree" data-keep="elfind" value="${h(st.elFind || '')}" spellcheck="false"></label>${shop ? `<button class="dv-b${shop.classList.contains('reveal') ? ' on' : ''}" type="button" data-dv="reveal" title="Show hidden form fields on the page">${lu('eye')}Hidden fields</button>` : ''}</div>
<div class="dv-split"><div class="dv-tree dv-scroll">${rows.join('')}</div><div class="dv-side">${tabsHTML([['styles', 'Styles'], ['box', 'Box'], ['sec', 'Security']], side, 'elside')}${sidePanel(tr.sel, side)}</div></div>`;
  };

  function sidePanel(n, which) {
    if (!n || n.nodeType !== 1) return '<div class="empty">Pick an element.</div>';
    const cs = getComputedStyle(n);
    if (which === 'styles') {
      const props = ['display', 'position', 'width', 'height', 'margin', 'padding', 'color', 'background-color', 'font-family', 'font-size', 'font-weight', 'border-radius', 'z-index', 'opacity'];
      return `<div class="dv-kv"><h4>${h(n.tagName.toLowerCase())}${h(n.id ? '#' + n.id : '')}${h([...n.classList].map(c => '.' + c).join(''))}</h4>${props.map(p => `<div><b>${p}</b><span>${h(cs.getPropertyValue(p))}</span></div>`).join('')}</div>`;
    }
    if (which === 'box') {
      const r = n.getBoundingClientRect();
      const px = s => Math.round(parseFloat(cs[s]) || 0);
      return `<div class="box"><small>margin ${px('marginTop')}</small><div class="bd"><small>border ${px('borderTopWidth')}</small><div class="pd"><small>padding ${px('paddingTop')}</small><div class="ct">${Math.round(r.width)} × ${Math.round(r.height)}</div></div></div></div><div class="dv-kv"><div><b>margin</b><span>${h(cs.margin)}</span></div><div><b>padding</b><span>${h(cs.padding)}</span></div></div>`;
    }
    const out = [];
    const form = n.closest('form');
    if (form) {
      out.push('<h4>Form</h4>');
      out.push(`<div><b>action</b><span>${h(form.getAttribute('action') || '(same page)')}</span></div><div><b>method</b><span>${h((form.getAttribute('method') || 'get').toUpperCase())}</span></div>`);
      for (const f of form.querySelectorAll('input')) {
        const flag = f.type === 'hidden' || (f.type === 'password' && f.autocomplete === 'off');
        out.push(`<div class="${flag ? 'flag' : ''}"><b>${h(f.name || '(no name)')}</b><span>${h(f.type)}${f.type === 'hidden' ? ` = ${h(f.value)}` : ''}${f.autocomplete ? ` · autocomplete ${h(f.autocomplete)}` : ''}</span></div>`);
      }
      if (form.querySelector('input[name=role]')) out.push('<div class="flag"><b>note</b><span>A hidden "role" field is sent with the form. Try changing it in Forge.</span></div>');
    }
    if (n.matches('a[target=_blank]') && !/noopener/.test(n.rel)) out.push('<div class="flag"><b>link</b><span>Opens a new tab without rel=noopener</span></div>');
    const handlers = [...n.attributes].filter(a => /^on/.test(a.name));
    if (handlers.length) out.push(`<h4>Inline handlers</h4>${handlers.map(a => `<div class="flag"><b>${h(a.name)}</b><span>${h(a.value)}</span></div>`).join('')}`);
    if (n.id === 's-results') out.push('<h4>Sink</h4><div class="flag"><b>innerHTML</b><span>The app writes the search text here with innerHTML (search.tsx:14). See Sinks.</span></div>');
    return `<div class="dv-kv">${out.join('') || '<div><b>—</b><span>Nothing security related on this element.</span></div>'}</div>`;
  }

  D.after.elements = box => {
    const tree = $('.dv-tree', box);
    if (!tree) return;
    const sel = $('.dv-node.sel', tree);
    if (sel && st.tree.scrollTo !== st.tree.sel) {
      st.tree.scrollTo = st.tree.sel;
      sel.scrollIntoView({ block: 'center' });
    }
    tree.addEventListener('pointerover', e => {
      const r = e.target.closest('.dv-node');
      if (r) D.hoverOn(st.tree.nodes[r.dataset.n].nodeType === 1 ? st.tree.nodes[r.dataset.n] : st.tree.nodes[r.dataset.n].parentElement);
    });
    tree.addEventListener('pointerleave', D.hoverOff);
    tree.addEventListener('click', e => {
      const tw = e.target.closest('[data-tw]');
      const r = e.target.closest('.dv-node');
      if (!r) return;
      const n = st.tree.nodes[r.dataset.n];
      if (tw && !tw.classList.contains('leaf')) {
        if (st.tree.open.has(n)) st.tree.open.delete(n);
        else st.tree.open.add(n);
      } else st.tree.sel = n.nodeType === 1 ? n : n.parentElement;
      D.paint();
    });
    tree.addEventListener('dblclick', e => {
      const r = e.target.closest('.dv-node');
      if (!r) return;
      const n = st.tree.nodes[r.dataset.n];
      const txt = $('.txt', r);
      const inp = document.createElement('input');
      inp.className = 'dv-in';
      inp.spellcheck = false;
      inp.value = n.nodeType === 3 ? n.textContent.trim() : [...n.attributes].map(a => `${a.name}="${a.value}"`).join(' ');
      txt.replaceWith(inp);
      inp.focus();
      inp.select();
      const done = ok => {
        if (ok && n.nodeType === 3) n.textContent = inp.value;
        else if (ok) {
          const tmp = document.createElement('div');
          tmp.innerHTML = `<i ${inp.value.replace(/[<>]/g, '')}></i>`;
          const src = tmp.firstChild;
          for (const a of [...n.attributes]) n.removeAttribute(a.name);
          for (const a of src ? [...src.attributes] : []) if (!/^on/i.test(a.name)) n.setAttribute(a.name, a.value);
        }
        D.paint();
      };
      inp.addEventListener('keydown', ev => {
        if (ev.key === 'Enter') done(true);
        else if (ev.key === 'Escape') done(false);
        ev.stopPropagation();
      });
      inp.addEventListener('blur', () => done(false));
    });
    const find = $('[data-keep="elfind"]', box);
    find.addEventListener('keydown', e => {
      if (e.key !== 'Enter') return;
      st.elFind = find.value;
      const q = find.value.toLowerCase();
      const root = D.pageRoot();
      const all = [...root.querySelectorAll('*')];
      const start = all.indexOf(st.tree.sel) + 1;
      const hit = [...all.slice(start), ...all.slice(0, start)].find(n => n.outerHTML.slice(0, 300).toLowerCase().includes(q) || (n.childElementCount === 0 && n.textContent.toLowerCase().includes(q)));
      if (hit) {
        D.selectNode(hit);
        D.paint();
        D.hoverOn(hit);
        setTimeout(D.hoverOff, 900);
      } else D.toast('No match');
    });
  };
  D.acts.elside = b => ((st.elSide = b.dataset.k), D.paint());
  D.acts.reveal = () => {
    const s = D.shopRoot();
    if (s) s.classList.toggle('reveal');
    D.paint();
  };

  st.store = {};
  function storeOf(j) {
    if (!st.store[j.id]) {
      st.store[j.id] = {
        cookies: [
          { name: 'session', value: `demo-sess-${j.id}-0000`, domain: HOST, path: '/', exp: 'Session', http: false, secure: true, same: 'Lax' },
          { name: 'csrf_token', value: 'demo-csrf-0000', domain: HOST, path: '/', exp: '1 day', http: true, secure: true, same: 'Strict' },
          { name: 'cart_id', value: `c-${j.uid || 0}`, domain: HOST, path: '/', exp: '30 days', http: false, secure: false, same: 'Lax' },
          { name: 'demo_track', value: 'u.8f31c0.demo', domain: 'track.demo-analytics.test', path: '/', exp: '2 years', http: false, secure: true, same: 'None' },
        ],
        local: [
          ...(j.uid ? [{ k: 'auth_token', v: D.token(j) }] : []),
          { k: 'cart', v: '[{"sku":"A-12","qty":1}]' },
          { k: 'feature_flags', v: '{"newCheckout":false,"debugPanel":false}' },
          { k: 'last_seen', v: '2026-11-19T00:41:12Z' },
        ],
        session: [{ k: 'checkout_step', v: '1' }, { k: 'ab_bucket', v: 'B' }],
        idb: [{ k: 'acme-cache › products', v: '6 records' }, { k: 'acme-cache › images', v: '14 records' }],
      };
    }
    return st.store[j.id];
  }
  const cookieWarn = c => [!c.http && c.name === 'session' && 'no HttpOnly', !c.secure && 'not Secure', c.same === 'None' && 'SameSite=None'].filter(Boolean);

  D.views.storage = (box, t) => {
    const j = D.jarOf(t);
    const s = storeOf(j);
    const tab = st.stTab || 'cookies';
    let body;
    if (tab === 'cookies') {
      body = `<table class="dv-table"><colgroup><col style="width:22%"><col><col style="width:18%"><col style="width:82px"><col style="width:30px"></colgroup><thead><tr><th>Name</th><th>Value</th><th>Flags</th><th>Notes</th><th></th></tr></thead><tbody>${s.cookies
        .map((c, i) => {
          const w = cookieWarn(c);
          return `<tr data-i="${i}" title="${h(c.domain)} · ${h(c.path)} · ${h(c.exp)}"><td>${h(c.name)}</td><td class="val" data-edit="cookie" data-i="${i}">${h(c.value)}</td><td>${[c.http && 'HttpOnly', c.secure && 'Secure', c.same].filter(Boolean).join(' · ')}</td><td>${w.length ? `<span class="sev ${c.name === 'session' ? 'h' : 'l'}" title="${h(w.join(', '))}">${h(w[0])}</span>` : ''}</td><td><button class="dv-b" type="button" data-dv="delck" data-i="${i}" title="Delete">${lu('trash')}</button></td></tr>`;
        })
        .join('')}</tbody></table>`;
    } else {
      const list = s[tab];
      body = `<table class="dv-table"><colgroup><col style="width:32%"><col></colgroup><thead><tr><th>Key</th><th>Value</th></tr></thead><tbody>${list
        .map((r, i) => `<tr${r.k === 'auth_token' || r.k === 'feature_flags' ? ' class="warn"' : ''}><td class="st">${h(r.k)}</td><td class="val" data-edit="${tab}" data-i="${i}">${h(r.v)}</td></tr>`)
        .join('')}</tbody></table>`;
    }
    box.innerHTML = `${tabsHTML([['cookies', 'Cookies'], ['local', 'Local storage'], ['session', 'Session storage'], ['idb', 'IndexedDB']], tab, 'sttab')}<div class="dv-tools"><span class="host mono" style="font-size:11.5px;color:hsl(var(--hue) 18% 62%)">Identity jar: <b style="color:hsl(${j.h} 70% 78%)">${h(j.name)}</b></span><span style="flex:1"></span><span style="font-size:11.5px;color:hsl(var(--hue) 16% 56%)">Double-click a value to edit it</span></div><div class="dv-scroll">${body}</div>`;
  };
  D.acts.sttab = b => ((st.stTab = b.dataset.k), D.paint());
  D.acts.delck = b => {
    storeOf(D.jarOf(D.tabNow())).cookies.splice(Number(b.dataset.i), 1);
    D.paint();
  };
  D.after.storage = (box, t) => {
    box.addEventListener('dblclick', e => {
      const td = e.target.closest('[data-edit]');
      if (!td) return;
      const s = storeOf(D.jarOf(t));
      const list = td.dataset.edit === 'cookie' ? s.cookies : s[td.dataset.edit];
      const row = list[Number(td.dataset.i)];
      const key = td.dataset.edit === 'cookie' ? 'value' : 'v';
      const inp = document.createElement('input');
      inp.className = 'dv-in';
      inp.value = row[key];
      td.replaceChildren(inp);
      inp.focus();
      inp.select();
      inp.addEventListener('keydown', ev => {
        ev.stopPropagation();
        if (ev.key === 'Enter') {
          row[key] = inp.value;
          D.toast('Saved');
          D.paint();
        } else if (ev.key === 'Escape') D.paint();
      });
      inp.addEventListener('blur', () => D.paint());
    });
  };

  const TYPES = [['all', 'All'], ['xhr', 'Fetch'], ['doc', 'Doc'], ['js', 'JS'], ['css', 'CSS'], ['img', 'Img'], ['font', 'Font'], ['ws', 'WS'], ['third', '3rd party']];
  D.views.network = (box, t) => {
    const all = D.netOf(t);
    const f = st.netF || 'all';
    const q = (st.netQ || '').toLowerCase();
    const list = all.filter(r => (f === 'all' || (f === 'third' ? r.third : r.type === f)) && (!q || r.url.toLowerCase().includes(q)));
    const span = Math.max(1000, ...all.map(r => r.t + r.dur));
    const sel = all.find(r => r.id === st.sel.net);
    const sz = all.reduce((s, r) => s + r.size, 0);
    box.innerHTML = `<div class="dv-tools"><label class="dv-find">${lu('list-filter')}<input type="text" placeholder="Filter by URL" data-keep="netq" value="${h(st.netQ || '')}" spellcheck="false"></label><button class="dv-b" type="button" data-dv="netclear" title="Clear">${lu('trash')}</button></div><div class="dv-tools"><div class="dv-chips">${TYPES.map(([id, n]) => `<button type="button" class="dv-chip${f === id ? ' on' : ''}" data-dv="netf" data-k="${id}">${n}</button>`).join('')}</div></div>
<div class="dv-split"><div class="dv-scroll"><table class="dv-table"><colgroup><col style="width:52px"><col><col style="width:44px"><col style="width:62px"><col style="width:22%"></colgroup><thead><tr><th>Method</th><th>Path</th><th>Status</th><th>Size</th><th>Waterfall</th></tr></thead><tbody>${list
      .map(r => {
        const cls = [r.id === st.sel.net && 'sel', r.fresh && 'new', r.third && 'third', r.st >= 400 && 'bad', r.st === 101 && 'warn'].filter(Boolean).join(' ');
        r.fresh = false;
        const m = r.type === 'ws' ? 'WS' : r.m;
        return `<tr class="${cls}" data-r="${r.id}"><td class="m-${m.toLowerCase()}">${m}</td><td class="u" title="${h(r.url)}">${r.third ? `<span style="opacity:.6">${h(r.host)}</span>` : ''}${h(r.third ? r.path : r.path)}</td><td class="st">${r.st}</td><td>${r.size ? kb(r.size) : '—'}</td><td><div class="wf"><i class="${r.type === 'xhr' ? 'x' : ''}" style="left:${(r.t / span) * 100}%;width:${Math.max(1.5, (r.dur / span) * 100)}%"></i></div></td></tr>`;
      })
      .join('')}</tbody></table></div>${sel ? netDetail(sel) : ''}</div><div class="dv-tools" style="min-height:28px;border-top:1px solid hsl(var(--hue) 40% 92% / .05);border-bottom:0;font-size:11px;color:hsl(var(--hue) 16% 58%)">${list.length} of ${all.length} requests · ${kb(sz)} · ${all.filter(r => r.third).length} to other sites</div>`;
  };

  function netDetail(r) {
    const tab = st.netTab || 'headers';
    let body = '';
    const kv = o => Object.entries(o).map(([k, v]) => `<div class="${/^(authorization|cookie|set-cookie|access-control-allow-origin|access-control-allow-credentials|server|x-powered-by|content-security-policy|x-role)$/.test(k) ? 'flag' : ''}"><b>${h(k)}</b><span>${h(v)}</span></div>`).join('');
    if (tab === 'headers') body = `<div class="dv-kv"><h4>General</h4><div><b>URL</b><span>${h(r.url)}</span></div><div><b>Status</b><span>${r.st}</span></div><div><b>Started by</b><span>${h(r.init)}</span></div><h4>Response headers</h4>${kv(r.rs) || '<div><b>—</b><span></span></div>'}<h4>Request headers</h4>${kv(r.rq) || '<div><b>—</b><span></span></div>'}</div>`;
    else if (tab === 'payload') {
      const qs = [...new URLSearchParams(r.path.split('?')[1] || '')];
      body = `<div class="dv-kv">${qs.length ? `<h4>Query</h4>${qs.map(([k, v]) => `<div><b>${h(k)}</b><span>${h(v)}</span></div>`).join('')}` : ''}${r.body ? `<h4>Body</h4></div><pre class="dv-raw">${h(pretty(r.body))}</pre>` : qs.length ? '</div>' : '<div><b>—</b><span>No payload</span></div></div>'}`;
    } else if (tab === 'response') body = `<pre class="dv-raw">${h(r.res ? pretty(r.res) : '(no body shown)')}</pre>`;
    else if (tab === 'timing') {
      const parts = [['Queued', 0.06], ['DNS', 0.08], ['Connect', 0.12], ['TLS', 0.14], ['Waiting', 0.42], ['Download', 0.18]];
      let at = 0;
      body = `<div class="dv-kv">${parts.map(([n, p]) => {
        const w = p * 100;
        const s = `<div><b>${n}</b><span><span style="display:block;height:8px;border-radius:4px;margin-top:4px;margin-left:${at}%;width:${w}%;background:linear-gradient(90deg,hsl(200 50% 60%/.5),hsl(200 60% 72%))"></span></span></div>`;
        at += w;
        return s;
      }).join('')}<div><b>Total</b><span>${r.dur} ms</span></div></div>`;
    } else body = `<div class="dv-kv">${(r.rq.cookie || '').split(/;\s*/).filter(Boolean).map(c => `<div><b>${h(c.split('=')[0])}</b><span>${h(c.split('=').slice(1).join('='))}</span></div>`).join('') || '<div><b>—</b><span>No cookies sent</span></div>'}</div>`;
    return `<div class="dv-detail">${tabsHTML([['headers', 'Headers'], ['payload', 'Payload'], ['response', 'Response'], ['timing', 'Timing'], ['cookies', 'Cookies']], tab, 'nettab')}<div class="dv-scroll">${body}</div><div class="dv-tools" style="border-top:1px solid hsl(var(--hue) 40% 92% / .05);border-bottom:0"><button class="dv-b solid" type="button" data-dv="toforge" data-r="${r.id}">${lu('hammer')}Send to Forge</button><button class="dv-b" type="button" data-dv="copyas" data-k="curl" data-r="${r.id}">curl</button><button class="dv-b" type="button" data-dv="copyas" data-k="fetch" data-r="${r.id}">fetch</button><button class="dv-b" type="button" data-dv="copyas" data-k="python" data-r="${r.id}">Python</button><span style="flex:1"></span><button class="dv-b" type="button" data-dv="pinreq" data-r="${r.id}" title="Pin to Notes">${lu('pin')}</button></div></div>`;
  }

  const reqOf = id => {
    const t = D.tabNow();
    return D.netOf(t).find(r => r.id === Number(id)) || st.sent.find(r => r.id === Number(id));
  };
  D.acts.netf = b => ((st.netF = b.dataset.k), D.paint());
  D.acts.nettab = b => ((st.netTab = b.dataset.k), D.paint());
  D.acts.netclear = () => {
    D.netOf(D.tabNow()).length = 0;
    st.sel.net = null;
    D.paint();
  };
  D.acts.toforge = b => {
    const r = reqOf(b.dataset.r);
    st.forge = { raw: toRaw(r), resp: null, base: r };
    st.fgTab = 'editor';
    D.open('forge');
  };
  D.acts.copyas = b => {
    const r = reqOf(b.dataset.r);
    D.copy(copyAs(r, b.dataset.k), b.dataset.k === 'python' ? 'Python requests code' : b.dataset.k);
  };
  D.acts.pinreq = b => {
    const r = reqOf(b.dataset.r);
    D.addNote({ sev: r.st >= 400 ? 'm' : 'i', title: `${r.m} ${r.path}`, detail: `${r.st} · ${r.url}` });
  };
  D.after.network = (box, t) => {
    const tb = $('tbody', box);
    if (tb)
      tb.addEventListener('click', e => {
        const tr = e.target.closest('tr[data-r]');
        if (!tr) return;
        st.sel.net = st.sel.net === Number(tr.dataset.r) ? null : Number(tr.dataset.r);
        D.paint();
      });
    const q = $('[data-keep="netq"]', box);
    q.addEventListener('input', () => {
      st.netQ = q.value;
      D.paint();
    });
    void t;
  };

  function toRaw(r) {
    const lines = [`${r.m} ${r.path} HTTP/2`, `host: ${r.host}`, ...Object.entries(r.rq).map(([k, v]) => `${k}: ${v}`)];
    return lines.join('\n') + '\n\n' + (r.body ? pretty(r.body) : '');
  }
  function fromRaw(raw, base) {
    const [head, ...rest] = raw.split(/\n\s*\n/);
    const lines = head.split('\n').filter(Boolean);
    const [m, path] = (lines.shift() || 'GET /').split(/\s+/);
    const rq = {};
    let host = base ? base.host : HOST;
    for (const l of lines) {
      const i = l.indexOf(':');
      if (i < 0) continue;
      const k = l.slice(0, i).trim().toLowerCase();
      const v = l.slice(i + 1).trim();
      if (k === 'host') host = v;
      else rq[k] = v;
    }
    let body = rest.join('\n\n').trim();
    try {
      if (body) body = JSON.stringify(JSON.parse(body));
    } catch (e) {
      void e;
    }
    return D.mk({ m: (m || 'GET').toUpperCase(), url: `https://${host}${path || '/'}`, rq, body, init: 'Forge' });
  }
  function copyAs(r, k) {
    const hs = Object.entries(r.rq);
    if (k === 'curl') return [`curl '${r.url}'`, r.m !== 'GET' ? `  -X ${r.m}` : '', ...hs.map(([a, b]) => `  -H '${a}: ${b}'`), r.body ? `  --data-raw '${r.body}'` : ''].filter(Boolean).join(' \\\n');
    if (k === 'fetch') return `await fetch(${JSON.stringify(r.url)}, ${JSON.stringify({ method: r.m, headers: r.rq, ...(r.body ? { body: r.body } : {}), credentials: 'include' }, null, 2)});`;
    return `import requests\n\nr = requests.request(\n    ${JSON.stringify(r.m)},\n    ${JSON.stringify(r.url)},\n    headers=${JSON.stringify(r.rq, null, 4).replace(/\n/g, '\n    ')},${r.body ? `\n    data=${JSON.stringify(r.body)},` : ''}\n)\nprint(r.status_code, r.text)`;
  }
  D.toRaw = toRaw;
  D.fromRaw = fromRaw;

  function respRaw(r) {
    return `HTTP/2 ${r.st}\n${Object.entries(r.rs).map(([k, v]) => `${k}: ${v}`).join('\n')}\n\n${pretty(r.res)}`;
  }

  D.views.forge = (box, t) => {
    const tab = st.fgTab || 'editor';
    const cur = st.forge && st.forge.caught ? st.queue.find(q => q.id === st.forge.caught) : null;
    if (!st.forge && st.queue.length) selectCaught(st.queue[0]);
    if (!st.forge) {
      const base = D.netOf(t).find(r => r.path.startsWith('/api/v2/orders')) || D.api('GET', '/api/v2/orders/10442', D.jarOf(t));
      st.forge = { raw: toRaw(base), resp: null, base };
    }
    const f = st.forge;
    const q = st.queue
      .map(x => `<button type="button" class="fg-item caught${f.caught === x.id ? ' on' : ''}" data-dv="fgpick" data-k="${x.id}"><span class="m-${x.r.m.toLowerCase()}">${x.r.m}</span>${h(x.r.path.split('?')[0])}</button>`)
      .concat(st.sent.slice(-8).reverse().map(s => `<button type="button" class="fg-item${f.sentId === s.id ? ' on' : ''}" data-dv="fghist" data-k="${s.id}"><span class="m-${s.m.toLowerCase()}">${s.m}</span>${h(s.path.split('?')[0])}<span style="opacity:.6">${s.st}</span></button>`))
      .join('');
    let main;
    if (tab === 'rules') {
      main = `<div class="dv-scroll"><div class="fg-rules"><p style="color:hsl(var(--hue) 16% 64%);line-height:1.5">Rules change every request from this tab before it leaves, including ones the page sends by itself.</p>${st.rules
        .map((r, i) => `<div class="fg-rule">${tog(r.on, 'rulon', 'Rule on')}<input data-rule="${i}" data-f="match" value="${h(r.match)}" placeholder="Match" spellcheck="false"><input data-rule="${i}" data-f="put" value="${h(r.put)}" placeholder="Replace with" spellcheck="false"><div class="seg2"><button type="button" class="${r.where === 'header' ? 'on' : ''}" data-dv="rulwhere" data-i="${i}" data-k="header">Header</button><button type="button" class="${r.where === 'body' ? 'on' : ''}" data-dv="rulwhere" data-i="${i}" data-k="body">Body</button></div></div>`)
        .join('')}<div><button class="dv-b" type="button" data-dv="ruladd">${lu('plus')}Add rule</button></div></div></div>`;
    } else {
      const diff = f.resp && f.prev && st.fgDiff ? diffHTML(respRaw(f.prev), respRaw(f.resp)) : '';
      main = `<div class="fg-ed"><div class="fg-col"><header>Request<span class="sp"></span>${cur ? `<button class="dv-b" type="button" data-dv="fgdrop">