(() => {
  'use strict';
  const $ = (s, r = document) => r.querySelector(s);
  const $$ = (s, r = document) => [...r.querySelectorAll(s)];
  const h = s => String(s == null ? '' : s).replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
  const lu = n => `<svg class="ico" viewBox="0 0 24 24" aria-hidden="true">${(window.NISLI_ICONS || {})[n] || ''}</svg>`;
  const kb = n => (n == null ? '–' : n < 1024 ? `${n} B` : n < 1048576 ? `${(n / 1024).toFixed(1)} KB` : `${(n / 1048576).toFixed(1)} MB`);
  const ms = n => (n == null ? '–' : n < 1000 ? `${Math.round(n)} ms` : `${(n / 1000).toFixed(2)} s`);
  const sev = s => `<span class="sev ${h(s)}">${s === 'h' ? 'High' : s === 'm' ? 'Med' : s === 'l' ? 'Low' : 'Info'}</span>`;
  const hostOf = u => {
    try {
      return new URL(u).host;
    } catch {
      return '';
    }
  };
  const store = {
    get(k, d) {
      try {
        const v = localStorage.getItem('nisli-dt-' + k);
        return v == null ? d : JSON.parse(v);
      } catch {
        return d;
      }
    },
    set(k, v) {
      try {
        localStorage.setItem('nisli-dt-' + k, JSON.stringify(v));
      } catch {}
    },
  };

  const GROUPS = [
    ['Inspect', [['elements', 'Elements', 'code-xml'], ['console', 'Console', 'square-terminal'], ['sources', 'Sources', 'file-code'], ['storage', 'Storage', 'database']]],
    ['Traffic', [['network', 'Network', 'activity'], ['forge', 'Forge', 'hammer'], ['tap', 'Tap', 'radio-tower'], ['endpoints', 'Endpoints', 'route'], ['proxy', 'Proxy', 'globe-lock']]],
    ['Hunt', [['xray', 'X-ray', 'scan-line'], ['secrets', 'Secrets', 'key-round'], ['sinks', 'Sinks', 'syringe'], ['stack', 'Stack', 'boxes'], ['jars', 'Jars', 'users']]],
    ['Notes', [['decoder', 'Decoder', 'binary'], ['notes', 'Notes', 'notebook-pen']]],
  ];
  const VIEWS = Object.fromEntries(GROUPS.flatMap(g => g[1].map(v => [v[0], { id: v[0], name: v[1], icon: v[2], group: g[0] }])));
  const OFFLINE = new Set(['decoder', 'notes']);
  const BLURB = {
    elements: 'The page’s HTML and the CSS behind each element. Hover a line to highlight it on the page, double-click to edit.',
    console: 'Messages, warnings and errors the page printed. Type any JavaScript to run it in the page. $0 is the selected element.',
    sources: 'The scripts and stylesheets this page loaded. Click a line number to set a breakpoint, then step through.',
    storage: 'Cookies, local storage, session storage and IndexedDB this site keeps. Click a value to edit it.',
    network: 'Everything the page downloaded or sent. Click a row for headers, cookies, payload and response.',
    forge: 'Catch requests mid-flight, change anything and let them go on, or send your own straight from Nisli.',
    tap: 'Live WebSocket frames and postMessage traffic of this page.',
    endpoints: 'Every API address this site talks to. Amber rows appear in its code but were never called.',
    proxy: 'Send this one tab through Burp, ZAP, Tor or any proxy while every other tab browses normally.',
    xray: 'A plain-English security report for this page, built from its headers, cookies, TLS and markup.',
    secrets: 'Keys, tokens and internal addresses left inside this page’s scripts, responses and storage.',
    sinks: 'Watches the calls that turn text into code (innerHTML, eval, document.write…) and shows what reached them.',
    stack: 'What this site is built with, detected locally from its code and headers. Nothing is looked up online.',
    jars: 'Saved logins for this site. Switch jars to test whether one account can reach another’s data.',
    decoder: 'Paste or select any scrambled text (Base64, JWT, hex, URL encoding) and turn it back into something readable.',
    notes: 'Everything you pinned while poking around, ready to export as a report.',
  };

  const st = {
    view: VIEWS[store.get('view')] ? store.get('view') : 'elements',
    dock: 'right',
    target: null,
    notes: store.get('notes', []),
    seq: 1,
    testing: new Set(),
    cleanup: new Map(),
  };

  const D = (window.D = { st, h, lu, kb, ms, sev, $, $$, hostOf, store, GROUPS, VIEWS, BLURB, views: {}, after: {}, acts: {}, resets: [], inits: [], onTarget: [] });

  document.body.innerHTML = `<aside class="dev open" id="dev" aria-label="Nisli DevTools"><div class="dv-grip"></div><nav class="dv-rail" aria-label="Panels"></nav><header class="dv-head"></header><div class="dv-body"></div></aside><div class="ctx" hidden role="menu"></div><div class="toast" role="status"></div>`;
  const dev = $('#dev');
  D.dev = dev;

  D.live = () => !!(st.target && st.target.live);

  function rail() {
    const nr = $('.dv-rail', dev);
    if (!nr.firstChild) {
      nr.innerHTML = GROUPS.map(([g, vs]) => `<small>${g}</small>${vs.map(([id, name, ic]) => `<button type="button" class="dv-ico" data-view="${id}" title="${name}">${lu(ic)}<span class="lbl">${name}</span><span class="n" hidden></span></button>`).join('')}`).join('');
    }
    $$('.dv-ico', nr).forEach(b => {
      const id = b.dataset.view;
      b.classList.toggle('on', st.view === id);
      const n = D.badge ? D.badge(id) : 0;
      const c = $('.n', b);
      c.hidden = !n;
      c.classList.toggle('m', id === 'notes' || id === 'forge');
      if (n && c.textContent !== String(n)) c.textContent = n;
    });
  }

  function head() {
    const t = st.target;
    const v = VIEWS[st.view];
    const testing = st.testing.size > 0;
    const host = t && t.url ? (hostOf(t.url) || t.url.slice(0, 60)) : 'New tab';
    const html = `<h2>${v.name}</h2><span class="dv-why" tabindex="0" aria-label="What is this?">${lu('info')}<span class="pop" role="tooltip">${BLURB[st.view]}</span></span><span class="host" title="${h(t ? t.url : '')}">${h(host)}</span><span class="dv-badge" title="${h([...st.testing].join(', '))} active on this tab"${testing ? '' : ' hidden'}>Testing</span><span class="sp"></span><button class="dv-b${D.picking ? ' on' : ''}" type="button" data-dv="pick" title="Pick an element   Ctrl Shift C"${D.live() ? '' : ' disabled'}>${lu('mouse-pointer-click')}</button><button class="dv-b" type="button" data-dv="dock" title="${st.dock === 'bottom' ? 'Dock to the right' : 'Dock to the bottom'}"${st.dock === 'float' ? ' hidden' : ''}>${lu(st.dock === 'bottom' ? 'panel-right' : 'panel-bottom')}</button><button class="dv-b${st.dock === 'float' ? ' on' : ''}" type="button" data-dv="float" title="${st.dock === 'float' ? 'Dock it back' : 'Open in its own window'}">${lu('external-link')}</button><button class="dv-b" type="button" data-dv="close" title="Close   F12">${lu('x')}</button>`;
    const hd = $('.dv-head', dev);
    if (hd.dataset.html !== html) {
      hd.dataset.html = html;
      hd.innerHTML = html;
    }
  }

  const STAY = ['.dv-detail', '.paused', '.dv-card.drop', '.dec-step', '.dbg'];
  let painting = false;
  function paint(fresh) {
    if (painting) return;
    painting = true;
    try {
      rail();
      head();
      document.body.classList.toggle('bottom', st.dock === 'bottom');
      document.body.classList.toggle('float', st.dock === 'float');
      const body = $('.dv-body', dev);
      const keep = body.firstElementChild && body.firstElementChild.dataset.v === st.view;
      const scrolls = keep ? $$('.dv-scroll, .dv-con, .el-scroll, .el-pane, .src-files, [data-keepscroll]', body).map(n => [n.scrollTop, n.scrollLeft]) : [];
      const box = document.createElement('div');
      box.className = 'dv-view' + (fresh ? ' in' : '');
      box.dataset.v = st.view;
      const view = D.views[st.view];
      if (!D.live() && !OFFLINE.has(st.view)) {
        box.innerHTML = `<div class="dv-off">${lu('scan-search')}<div>${st.target && st.target.url ? `<b>${h(hostOf(st.target.url) || st.target.url)}</b> is asleep.<br>Wake the tab to inspect it.` : 'Open a site in this tab to inspect it.'}</div></div>`;
      } else if (view) {
        try {
          view(box);
        } catch (e) {
          console.error(e);
          box.innerHTML = `<div class="dv-off">${lu('circle-alert')}<div>This panel hit an error.<br><code>${h(e.message)}</code></div></div>`;
        }
      }
      if (keep) {
        STAY.forEach(s => {
          const n = body.querySelectorAll(s).length;
          [...box.querySelectorAll(s)].slice(0, n).forEach(e => e.classList.add('stay'));
        });
      }
      const act = document.activeElement;
      const focus = act && body.contains(act) && act.dataset.keep;
      const sel = focus && act.setSelectionRange ? [act.selectionStart, act.selectionEnd] : null;
      body.replaceChildren(box);
      if (keep) $$('.dv-scroll, .dv-con, .el-scroll, .el-pane, .src-files, [data-keepscroll]', body).forEach((n, i) => scrolls[i] && ((n.scrollTop = scrolls[i][0]), (n.scrollLeft = scrolls[i][1])));
      if (focus) {
        const f = $(`[data-keep="${focus}"]`, body);
        if (f) {
          f.focus({ preventScroll: true });
          if (sel && f.setSelectionRange) f.setSelectionRange(sel[0], sel[1]);
        }
      }
      if ((D.live() || OFFLINE.has(st.view)) && D.after[st.view]) {
        try {
          D.after[st.view](box);
        } catch (e) {
          console.error(e);
        }
      }
    } finally {
      painting = false;
    }
  }
  D.paint = () => paint(false);
  D.repaint = () => paint(false);
  let soonT = 0;
  D.soon = view => {
    if (view && view !== st.view && !(Array.isArray(view) && view.includes(st.view))) {
      rail();
      return;
    }
    if (soonT) return;
    soonT = setTimeout(() => {
      soonT = 0;
      if (D.busy && D.busy()) return D.soon();
      paint(false);
    }, 120);
  };
  D.chrome = () => {
    rail();
    head();
  };

  D.open = view => {
    if (!VIEWS[view]) return;
    const was = st.view;
    st.view = view;
    store.set('view', view);
    if (D.shown && D.shown[view]) D.shown[view]();
    paint(was !== view);
  };

  let toastT = 0;
  D.toast = text => {
    const t = $('.toast');
    t.textContent = text;
    t.classList.add('on');
    clearTimeout(toastT);
    toastT = setTimeout(() => t.classList.remove('on'), 2200);
  };
  D.copy = (text, what) => {
    CDP.shell('copy', { text: String(text) });
    D.toast(`${what || 'Text'} copied`);
  };
  D.addNote = item => {
    const t = st.target;
    st.notes.unshift({ id: Date.now() + Math.random(), host: t ? hostOf(t.url) || 'page' : 'page', at: Date.now(), note: '', ...item });
    store.set('notes', st.notes);
    D.toast('Pinned to Notes');
    rail();
  };
  D.saveNotes = () => store.set('notes', st.notes);
  D.testing = (what, on) => {
    if (on) st.testing.add(what);
    else st.testing.delete(what);
    head();
  };
  D.cleanup = (key, msgs) => {
    if (msgs && msgs.length) st.cleanup.set(key, msgs);
    else st.cleanup.delete(key);
    CDP.shell('cleanup', { msgs: [...st.cleanup.values()].flat() });
  };

  const ctx = $('.ctx');
  let ctxRun = [];
  D.menu = (items, x, y) => {
    ctxRun = [];
    ctx.innerHTML = items
      .filter(Boolean)
      .map(it => {
        if (it === '-') return '<hr>';
        ctxRun.push(it[2]);
        return `<button type="button" role="menuitem" data-i="${ctxRun.length - 1}"${it[3] ? ' disabled' : ''}><span>${h(it[0])}</span>${it[1] ? `<kbd>${h(it[1])}</kbd>` : ''}</button>`;
      })
      .join('');
    ctx.hidden = false;
    const w = ctx.offsetWidth;
    const hh = ctx.offsetHeight;
    ctx.style.left = Math.max(6, Math.min(x, innerWidth - w - 6)) + 'px';
    ctx.style.top = Math.max(6, Math.min(y, innerHeight - hh - 6)) + 'px';
    const first = $('button:not([disabled])', ctx);
    if (first) first.focus({ preventScroll: true });
  };
  D.closeMenu = () => (ctx.hidden = true);
  ctx.addEventListener('click', e => {
    const b = e.target.closest('[data-i]');
    if (!b) return;
    ctx.hidden = true;
    const fn = ctxRun[Number(b.dataset.i)];
    if (fn) fn();
  });
  ctx.addEventListener('keydown', e => {
    const list = $$('button:not([disabled])', ctx);
    const i = list.indexOf(document.activeElement);
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault();
      list[(i + (e.key === 'ArrowDown' ? 1 : -1) + list.length) % list.length].focus();
    }
    if (e.key === 'Escape') ctx.hidden = true;
  });
  addEventListener('pointerdown', e => {
    if (!ctx.hidden && !ctx.contains(e.target)) ctx.hidden = true;
  }, true);
  addEventListener('blur', () => (ctx.hidden = true));
  addEventListener('contextmenu', e => {
    if (!e.target.closest('input, textarea, [contenteditable]')) e.preventDefault();
  });

  dev.addEventListener('click', e => {
    const v = e.target.closest('[data-view]');
    if (v && v.closest('.dv-rail')) return D.open(v.dataset.view);
    const b = e.target.closest('[data-dv]');
    if (!b || b.disabled) return;
    const a = b.dataset.dv;
    if (a === 'close') CDP.shell('close');
    else if (a === 'dock') CDP.shell('dock', { to: st.dock === 'bottom' ? 'right' : 'bottom' });
    else if (a === 'float') CDP.shell('dock', { to: st.dock === 'float' ? 'right' : 'float' });
    else if (D.acts[a]) D.acts[a](b, e);
  });
  $('.dv-grip', dev).addEventListener('pointerdown', e => {
    e.preventDefault();
    CDP.shell('grab');
  });

  addEventListener('keydown', e => {
    const k = e.key.toLowerCase();
    if (k === 'escape' && !ctx.hidden) return (ctx.hidden = true);
    if ((e.ctrlKey || e.metaKey) && k === 'f' && !e.shiftKey) {
      const f = $('[data-find]', dev);
      if (f) {
        e.preventDefault();
        f.focus();
        f.select && f.select();
      }
    }
    if ((e.ctrlKey || e.metaKey) && e.shiftKey && k === 'p') {
      e.preventDefault();
      quick();
    }
    if (e.ctrlKey && !e.shiftKey && !e.altKey && /^[1-9]$/.test(e.key)) {
      const all = GROUPS.flatMap(g => g[1]);
      const v = all[Number(e.key) - 1];
      if (v) {
        e.preventDefault();
        D.open(v[0]);
      }
    }
  });
  function quick() {
    const r = dev.getBoundingClientRect();
    D.menu(GROUPS.flatMap(g => g[1]).map(([id, name], i) => [name, i < 9 ? `Ctrl ${i + 1}` : '', () => D.open(id)]), r.left + 160, r.top + 46);
  }

  document.addEventListener('mouseup', e => {
    const old = $('.sel-chip');
    if (old && !old.contains(e.target)) old.remove();
    setTimeout(() => {
      const s = getSelection();
      const text = s ? String(s).trim() : '';
      if (!text || text.length < 4 || text.length > 8000) return;
      if (e.target.closest('input, textarea, .sel-chip')) return;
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
          if (D.decodeText) D.decodeText(text);
          D.open('decoder');
        } else if (b.dataset.c === 'pin') D.addNote({ sev: 'i', title: 'Selected text', detail: text.slice(0, 600) });
        else D.copy(text);
        c.remove();
      });
      document.body.append(c);
    }, 0);
  });

  function theme(m) {
    const r = document.documentElement.style;
    if (m.hue != null) r.setProperty('--hue', m.hue);
    if (m.accent) r.setProperty('--accent', m.accent);
    if (m.sat != null) r.setProperty('--sat', m.sat);
  }

  let attachSeq = 0;
  async function attach(t) {
    const same = st.target && t && st.target.id === t.id && st.target.live && t.live;
    if (t.dock) st.dock = t.dock;
    if (same) {
      Object.assign(st.target, t);
      return D.chrome();
    }
    st.target = t;
    const mine = ++attachSeq;
    CDP.drop();
    st.testing.clear();
    st.cleanup.clear();
    D.picking = false;
    D.resets.forEach(f => {
      try {
        f();
      } catch (e) {
        console.error(e);
      }
    });
    paint(true);
    if (!t.live) return;
    for (const f of D.inits) {
      try {
        await f();
      } catch (e) {
        console.error(e);
      }
      if (mine !== attachSeq) return;
    }
    D.onTarget.forEach(f => f());
    paint(false);
  }

  CDP.onHost = m => {
    if (m.type === 'target') attach(m);
    else if (m.type === 'theme') theme(m);
    else if (m.type === 'dock') {
      st.dock = m.dock;
      paint(false);
    } else if (m.type === 'url' && st.target) {
      st.target.url = m.url;
      if (m.title != null) st.target.title = m.title;
      head();
    } else if (m.type === 'view') D.open(m.view);
    else if (m.type === 'pick') D.acts.pick && D.acts.pick();
    else if (m.type === 'unpick') D.unpick && D.unpick();
    else if (m.type === 'inspect') D.inspectAt && D.inspectAt(m.x, m.y);
    else if (m.type === 'sent') D.sent && D.sent(m);
    else if (m.type === 'proxy') D.proxied && D.proxied(m);
    else if (m.type === 'toast') D.toast(m.text);
  };

  CDP.on('Page.frameNavigated', p => {
    if (p.frame && !p.frame.parentId && st.target) {
      st.target.url = p.frame.url;
      head();
    }
  });

  addEventListener('load', () => {
    paint(true);
    CDP.shell('ready');
  });
})();
