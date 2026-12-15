(() => {
  'use strict';
  const { st, h, lu, $, $$, views: V, acts: A, kb } = D;
  const T = { kind: 'cookies', cookies: null, local: null, session: null, idb: null, db: null, store: null, rows: null, caches: null, cache: null, entries: null, sel: null, q: '' };
  D.T = T;
  const origin = () => {
    try {
      return new URL(st.target.url).origin;
    } catch {
      return '';
    }
  };
  D.resets.push(() => Object.assign(T, { cookies: null, local: null, session: null, idb: null, db: null, store: null, rows: null, caches: null, cache: null, entries: null, sel: null }));
  CDP.on('Page.frameNavigated', p => {
    if (!p.frame.parentId) Object.assign(T, { cookies: null, local: null, session: null, idb: null, db: null, rows: null, caches: null, entries: null, sel: null });
  });

  async function cookies() {
    const tree = await CDP.try('Page.getFrameTree');
    const urls = [];
    const walk = f => {
      if (f.frame && /^https?:/.test(f.frame.url)) urls.push(f.frame.url);
      (f.childFrames || []).forEach(walk);
    };
    if (tree) walk(tree.frameTree);
    if (!urls.length && st.target.url) urls.push(st.target.url);
    const r = await CDP.try('Network.getCookies', { urls });
    T.cookies = r ? r.cookies : [];
    D.soon('storage');
  }
  D.cookies = async () => {
    await cookies();
    return T.cookies;
  };
  const evalv = async expr => {
    const r = await CDP.try('Runtime.evaluate', { expression: expr, returnByValue: true });
    return r && r.result ? r.result.value : null;
  };
  async function kv(which) {
    const v = await evalv(`(()=>{try{const s=${which}Storage;return Object.keys(s).map(k=>[k,s.getItem(k)])}catch(e){return null}})()`);
    T[which] = v || [];
    D.soon('storage');
  }
  D.storageItems = async which => {
    await kv(which);
    return T[which];
  };
  async function idb() {
    await CDP.try('IndexedDB.enable');
    const r = await CDP.try('IndexedDB.requestDatabaseNames', { securityOrigin: origin() });
    T.idb = r ? r.databaseNames : [];
    D.soon('storage');
  }
  async function openDb(name) {
    T.db = name;
    T.rows = null;
    const r = await CDP.try('IndexedDB.requestDatabase', { securityOrigin: origin(), databaseName: name });
    T.dbInfo = r ? r.databaseWithObjectStores : null;
    T.store = T.dbInfo && T.dbInfo.objectStores[0] ? T.dbInfo.objectStores[0].name : null;
    if (T.store) await rows();
    D.soon('storage');
  }
  async function rows() {
    const r = await CDP.try('IndexedDB.requestData', { securityOrigin: origin(), databaseName: T.db, objectStoreName: T.store, indexName: '', skipCount: 0, pageSize: 100 });
    T.rows = r ? r.objectStoreDataEntries : [];
    T.more = r && r.hasMore;
    D.soon('storage');
  }
  async function caches() {
    const r = await CDP.try('CacheStorage.requestCacheNames', { securityOrigin: origin() });
    T.caches = r ? r.caches : [];
    D.soon('storage');
  }
  async function entries(id) {
    T.cache = id;
    const r = await CDP.try('CacheStorage.requestEntries', { cacheId: id, skipCount: 0, pageSize: 100 });
    T.entries = r ? r.cacheDataEntries : [];
    D.soon('storage');
  }
  function load() {
    if (T.kind === 'cookies' && !T.cookies) cookies();
    if (T.kind === 'local' && !T.local) kv('local');
    if (T.kind === 'session' && !T.session) kv('session');
    if (T.kind === 'idb' && !T.idb) idb();
    if (T.kind === 'cache' && !T.caches) caches();
  }
  const fmtExp = c => (c.session || c.expires <= 0 ? 'Session' : new Date(c.expires * 1000).toISOString().slice(0, 16).replace('T', ' '));
  const roShort = o => (!o ? '' : o.type === 'string' ? o.value : o.preview ? (o.preview.properties || []).map(p => `${p.name}: ${p.value}`).join(', ') : o.description || String(o.value));

  V.storage = box => {
    load();
    const kinds = [['cookies', 'Cookies'], ['local', 'Local storage'], ['session', 'Session storage'], ['idb', 'IndexedDB'], ['cache', 'Cache']];
    const q = T.q.toLowerCase();
    let body = '';
    if (T.kind === 'cookies') {
      const list = (T.cookies || []).filter(c => !q || c.name.toLowerCase().includes(q) || c.value.toLowerCase().includes(q));
      body = T.cookies == null ? '<div class="scan-note">Reading cookies…</div>' : `<table class="dv-table st-tbl"><colgroup><col style="width:20%"><col><col style="width:18%"><col style="width:9%"><col style="width:13%"><col style="width:20%"><col style="width:30px"></colgroup><thead><tr><th>Name</th><th>Value</th><th>Domain</th><th>Path</th><th>Expires</th><th>Flags</th><th></th></tr></thead><tbody>${list
        .map((c, i) => `<tr class="${c.httpOnly && c.secure ? '' : 'warn'}${T.sel === 'c' + i ? ' sel' : ''}" data-ck="${(T.cookies || []).indexOf(c)}"><td title="${h(c.name)}">${h(c.name)}</td><td contenteditable spellcheck="false" data-ckval title="${h(c.value)}">${h(c.value)}</td><td class="u" title="${h(c.domain)}">${h(c.domain)}</td><td class="u">${h(c.path)}</td><td class="u">${h(fmtExp(c))}</td><td class="st">${[c.httpOnly ? 'HttpOnly' : '', c.secure ? 'Secure' : '✗Secure', c.sameSite ? 'SameSite=' + c.sameSite : '', c.partitionKey ? 'Partitioned' : ''].filter(Boolean).join(' ')}</td><td><button class="dv-b del" type="button" data-ckdel="${(T.cookies || []).indexOf(c)}" title="Delete">${lu('trash')}</button></td></tr>`)
        .join('')}</tbody></table>${list.length ? '' : '<div class="empty">No cookies for this page.</div>'}<div class="px-custom"><input class="dv-in" data-keep="cknew" placeholder="Add a cookie: name=value" spellcheck="false"><button class="dv-b" type="button" data-dv="ckadd">${lu('plus')}Add</button></div>`;
    } else if (T.kind === 'local' || T.kind === 'session') {
      const all = T[T.kind];
      const list = (all || []).filter(([k, v]) => !q || k.toLowerCase().includes(q) || String(v).toLowerCase().includes(q));
      body = all == null ? '<div class="scan-note">Reading…</div>' : `<table class="dv-table st-tbl"><colgroup><col style="width:30%"><col><col style="width:30px"></colgroup><thead><tr><th>Key</th><th>Value</th><th></th></tr></thead><tbody>${list.map(([k, v]) => `<tr data-kvk="${h(k)}"${T.sel === k ? ' class="sel"' : ''}><td title="${h(k)}">${h(k)}</td><td${String(v).length > 2000 || /[\r\0]/.test(v) ? '' : ' contenteditable spellcheck="false"'} data-kvval title="${h(String(v).slice(0, 400))}">${h(String(v).slice(0, 2000))}</td><td><button class="dv-b del" type="button" data-kvdel="${h(k)}" title="Delete">${lu('trash')}</button></td></tr>`).join('')}</tbody></table>${list.length ? '' : `<div class="empty">Nothing in ${T.kind} storage.</div>`}<div class="px-custom"><input class="dv-in" data-keep="kvnew" placeholder="Add: key=value" spellcheck="false"><button class="dv-b" type="button" data-dv="kvadd">${lu('plus')}Add</button></div>`;
      if (T.sel != null) {
        const v = (all || []).find(x => x[0] === T.sel);
        if (v) body += `<div class="dv-detail"><div class="dv-tabs"><button class="dv-tab on">${h(v[0])}</button><span style="flex:1"></span><button class="dv-b" type="button" data-dv="kvdecode">${lu('binary')}Decode</button><button class="dv-b" type="button" data-dv="kvcopy">${lu('copy')}</button></div><div class="dv-scroll"><pre class="dv-raw big">${h(pretty(v[1]))}</pre></div></div>`;
      }
    } else if (T.kind === 'idb') {
      if (T.idb == null) body = '<div class="scan-note">Reading databases…</div>';
      else if (!T.idb.length) body = '<div class="empty">This site has no IndexedDB databases.</div>';
      else {
        body = `<div class="dv-tools" style="min-height:34px">${T.idb.map(n => `<button class="dv-chip${T.db === n ? ' on' : ''}" data-db="${h(n)}">${lu('database')} ${h(n)}</button>`).join('')}${T.db ? `<span style="flex:1"></span><button class="dv-b" type="button" data-dv="dbdel" title="Delete this database">${lu('trash')}</button>` : ''}</div>`;
        if (T.dbInfo) body += `<div class="dv-tools" style="min-height:32px">${T.dbInfo.objectStores.map(s => `<button class="dv-chip${T.store === s.name ? ' on' : ''}" data-os="${h(s.name)}">${h(s.name)}</button>`).join('')}${T.store ? `<span style="flex:1"></span><button class="dv-b" type="button" data-dv="osclear" title="Clear this store">${lu('trash')}Clear</button>` : ''}</div>`;
        if (T.rows) body += `<table class="dv-table"><colgroup><col style="width:30%"><col></colgroup><thead><tr><th>Key</th><th>Value</th></tr></thead><tbody>${T.rows.map(r => `<tr><td>${h(roShort(r.primaryKey || r.key))}</td><td title="${h(roShort(r.value))}">${h(roShort(r.value))}</td></tr>`).join('')}</tbody></table>${T.rows.length ? '' : '<div class="empty">Empty store.</div>'}${T.more ? '<div class="scan-note">Showing the first 100 entries.</div>' : ''}`;
      }
    } else if (T.kind === 'cache') {
      if (T.caches == null) body = '<div class="scan-note">Reading caches…</div>';
      else if (!T.caches.length) body = '<div class="empty">No Cache Storage for this site.</div>';
      else body = `<div class="dv-tools" style="min-height:34px">${T.caches.map(c => `<button class="dv-chip${T.cache === c.cacheId ? ' on' : ''}" data-cache="${h(c.cacheId)}">${h(c.cacheName)}</button>`).join('')}</div>${T.entries ? `<table class="dv-table"><colgroup><col><col style="width:12%"><col style="width:18%"></colgroup><thead><tr><th>URL</th><th>Status</th><th>Type</th></tr></thead><tbody>${T.entries.map(e => `<tr><td title="${h(e.requestURL)}">${h(e.requestURL)}</td><td class="st">${e.responseStatus}</td><td class="u">${h(e.responseType)}</td></tr>`).join('')}</tbody></table>` : ''}`;
    }
    box.innerHTML = `<div class="dv-tools"><div class="dv-chips">${kinds.map(([k, l]) => `<button class="dv-chip${T.kind === k ? ' on' : ''}" data-sk="${k}">${l}</button>`).join('')}</div><div class="dv-find" style="max-width:200px">${lu('search')}<input data-keep="stq" data-find placeholder="Filter" value="${h(T.q)}" spellcheck="false"></div><span style="flex:1"></span><button class="dv-b" type="button" data-dv="streload" title="Reload">${lu('rotate-cw')}</button><button class="dv-b" type="button" data-dv="stwipe" title="Clear all data this site stores">${lu('trash-2')}Clear site</button></div><div class="dv-scroll" data-keepscroll>${body}</div>`;
  };
  function pretty(v) {
    try {
      return JSON.stringify(JSON.parse(v), null, 2);
    } catch {
      return String(v);
    }
  }
  const jsStr = s => JSON.stringify(String(s));
  D.after.storage = box => {
    box.addEventListener('click', async e => {
      const sk = e.target.closest('[data-sk]');
      if (sk) {
        T.kind = sk.dataset.sk;
        T.sel = null;
        return D.paint();
      }
      const del = e.target.closest('[data-ckdel]');
      if (del) {
        const c = T.cookies[Number(del.dataset.ckdel)];
        await CDP.try('Network.deleteCookies', { name: c.name, domain: c.domain, path: c.path });
        return cookies();
      }
      const kd = e.target.closest('[data-kvdel]');
      if (kd) {
        await evalv(`${T.kind}Storage.removeItem(${jsStr(kd.dataset.kvdel)})`);
        return kv(T.kind);
      }
      const row = e.target.closest('[data-kvk]');
      if (row && !e.target.closest('[contenteditable]')) {
        T.sel = T.sel === row.dataset.kvk ? null : row.dataset.kvk;
        return D.paint();
      }
      const db = e.target.closest('[data-db]');
      if (db) return openDb(db.dataset.db);
      const os = e.target.closest('[data-os]');
      if (os) {
        T.store = os.dataset.os;
        return rows();
      }
      const ca = e.target.closest('[data-cache]');
      if (ca) return entries(ca.dataset.cache);
    });
    box.addEventListener('keydown', e => {
      const cell = e.target.closest('[contenteditable]');
      if (!cell) return;
      e.stopPropagation();
      if (e.key === 'Enter') {
        e.preventDefault();
        cell.blur();
      }
      if (e.key === 'Escape') {
        cell.dataset.cancel = '1';
        cell.blur();
      }
    });
    box.addEventListener('focusout', async e => {
      const cell = e.target.closest('[contenteditable]');
      if (!cell) return;
      if (cell.dataset.cancel) return D.paint();
      const v = cell.textContent;
      const ck = cell.closest('[data-ck]');
      if (ck && cell.hasAttribute('data-ckval')) {
        const c = T.cookies[Number(ck.dataset.ck)];
        if (v === c.value) return;
        const ok = await CDP.try('Network.setCookie', { name: c.name, value: v, domain: c.domain, path: c.path, secure: c.secure, httpOnly: c.httpOnly, sameSite: c.sameSite, expires: c.session ? undefined : c.expires });
        D.toast(ok && ok.success !== false ? 'Cookie saved' : 'The browser refused that cookie');
        return cookies();
      }
      const r = cell.closest('[data-kvk]');
      if (r && cell.hasAttribute('data-kvval')) {
        const o = (T[T.kind] || []).find(x => x[0] === r.dataset.kvk);
        if (o && v === String(o[1])) return;
        await evalv(`${T.kind}Storage.setItem(${jsStr(r.dataset.kvk)}, ${jsStr(v)})`);
        return kv(T.kind);
      }
    });
    const q = $('[data-keep="stq"]', box);
    q.addEventListener('input', () => {
      T.q = q.value;
      clearTimeout(T._qt);
      T._qt = setTimeout(() => D.paint(), 120);
    });
    box.addEventListener('keydown', e => {
      if (e.key !== 'Enter') return;
      if (e.target.dataset.keep === 'cknew') A.ckadd();
      if (e.target.dataset.keep === 'kvnew') A.kvadd();
    });
  };
  A.ckadd = async () => {
    const inp = $('[data-keep="cknew"]', D.dev);
    const m = inp && inp.value.match(/^\s*([^=;\s]+)\s*=\s*([^;]*)/);
    if (!m) return D.toast('Write it as name=value');
    const ok = await CDP.try('Network.setCookie', { name: m[1], value: m[2], url: st.target.url });
    D.toast(ok && ok.success !== false ? 'Cookie added' : 'The browser refused that cookie');
    cookies();
  };
  A.kvadd = async () => {
    const inp = $('[data-keep="kvnew"]', D.dev);
    const v = inp ? inp.value : '';
    const i = v.indexOf('=');
    if (i < 1) return D.toast('Write it as key=value');
    await evalv(`${T.kind}Storage.setItem(${jsStr(v.slice(0, i).trim())}, ${jsStr(v.slice(i + 1))})`);
    kv(T.kind);
  };
  A.kvcopy = () => {
    const v = (T[T.kind] || []).find(x => x[0] === T.sel);
    if (v) D.copy(v[1], 'Value');
  };
  A.kvdecode = () => {
    const v = (T[T.kind] || []).find(x => x[0] === T.sel);
    if (v && D.decodeText) {
      D.decodeText(v[1]);
      D.open('decoder');
    }
  };
  A.streload = () => {
    Object.assign(T, { cookies: null, local: null, session: null, idb: null, caches: null, rows: null, entries: null });
    D.paint();
  };
  A.stwipe = async () => {
    const o = origin();
    if (!o) return;
    if (!T.confirm || Date.now() - T.confirm > 4000) {
      T.confirm = Date.now();
      return D.toast(`Press Clear site again to wipe everything ${D.hostOf(o)} stores`);
    }
    T.confirm = 0;
    await CDP.try('Storage.clearDataForOrigin', { origin: o, storageTypes: 'all' });
    const all = T.cookies || [];
    for (const c of all) await CDP.try('Network.deleteCookies', { name: c.name, domain: c.domain, path: c.path });
    D.toast(`Cleared all data for ${D.hostOf(o)}`);
    A.streload();
  };
  A.dbdel = async () => {
    await CDP.try('IndexedDB.deleteDatabase', { securityOrigin: origin(), databaseName: T.db });
    T.db = null;
    T.dbInfo = null;
    T.rows = null;
    idb();
  };
  A.osclear = async () => {
    await CDP.try('IndexedDB.clearObjectStore', { securityOrigin: origin(), databaseName: T.db, objectStoreName: T.store });
    rows();
  };
})();
