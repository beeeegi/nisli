(() => {
  'use strict';
  const { st, h, lu, $, $$, views: V, acts: A, kb, ms, store } = D;
  const F = { catching: false, onlyApi: store.get('forge-api', true), queue: [], pick: null, ed: null, res: null, sending: false, hist: [], rules: store.get('forge-rules', [{ on: false, where: 'header', match: 'X-Role: customer', put: 'X-Role: admin' }]), showRules: false, copyAs: 'curl', mode: 'send' };
  D.F = F;
  const API = new Set(['XHR', 'Fetch', 'EventSource', 'Other']);
  const rulesOn = () => F.rules.some(r => r.on && r.match);
  const b64 = s => btoa(unescape(encodeURIComponent(s)));
  const unb64 = s => {
    try {
      return decodeURIComponent(escape(atob(s)));
    } catch {
      return atob(s);
    }
  };

  async function release(q) {
    if (q.ruled && (await CDP.try('Fetch.continueRequest', { requestId: q.id, url: q.url, method: q.m, headers: toList(q.headers), postData: q.body !== q.orig ? b64(q.body) : undefined }))) return;
    await CDP.try('Fetch.continueRequest', { requestId: q.id });
  }
  async function sync() {
    if (!F.catching && F.queue.length) {
      const list = F.queue;
      F.queue = [];
      F.pick = null;
      F.ed = null;
      for (const q of list) await release(q);
    }
    const need = F.catching || rulesOn();
    if (need) await CDP.try('Fetch.enable', { patterns: [{ urlPattern: '*', requestStage: 'Request' }] });
    else await CDP.try('Fetch.disable');
    D.testing('Forge', need);
    D.cleanup('forge', need ? [{ method: 'Fetch.disable' }] : null);
  }
  function applyRules(req) {
    const out = { url: req.url, method: req.method, headers: { ...req.headers }, body: req.postData || '' };
    let hit = false;
    for (const r of F.rules) {
      if (!r.on || !r.match) continue;
      if (r.where === 'url' && out.url.includes(r.match)) {
        out.url = out.url.split(r.match).join(r.put);
        hit = true;
      }
      if (r.where === 'body' && out.body.includes(r.match)) {
        out.body = out.body.split(r.match).join(r.put);
        hit = true;
      }
      if (r.where === 'header') {
        const [mk, ...mv] = r.match.split(':');
        const [pk, ...pv] = r.put.split(':');
        const name = Object.keys(out.headers).find(k => k.toLowerCase() === mk.trim().toLowerCase());
        if (name && (!mv.length || out.headers[name].trim() === mv.join(':').trim())) {
          delete out.headers[name];
          if (r.put.trim() && /^[!#$%&'*+.^_`|~0-9A-Za-z-]+$/.test(pk.trim())) out.headers[pk.trim()] = pv.join(':').trim();
          hit = true;
        }
      }
    }
    return hit ? out : null;
  }
  const toList = o => Object.entries(o).map(([name, value]) => ({ name, value: String(value) }));
  CDP.on('Fetch.requestPaused', async p => {
    const req = p.request;
    const ruled = applyRules(req);
    const wantCatch = F.catching && (!F.onlyApi || API.has(p.resourceType));
    if (!wantCatch) {
      if (ruled && (await CDP.try('Fetch.continueRequest', { requestId: p.requestId, url: ruled.url, method: ruled.method, headers: toList(ruled.headers), postData: ruled.body !== (req.postData || '') ? b64(ruled.body) : undefined }))) return;
      return CDP.try('Fetch.continueRequest', { requestId: p.requestId });
    }
    const src = ruled || { url: req.url, method: req.method, headers: req.headers, body: req.postData || '' };
    F.queue.push({ id: p.requestId, type: p.resourceType, m: src.method, url: src.url, headers: src.headers, body: src.body, orig: req.postData || '', ruled: !!ruled, at: Date.now() });
    if (!F.pick) pickQ(F.queue[0].id);
    D.chrome();
    if (st.view === 'forge') {
      D.paint();
      frost();
    } else D.soon('forge');
  });
  D.resets.push(() => {
    F.catching = false;
    F.queue = [];
    F.pick = null;
    F.fake = null;
  });
  D.onTarget.push(() => {
    if (rulesOn()) sync();
  });

  D.toForge = r => {
    F.pick = null;
    F.ed = { m: r.m, url: r.url, headers: r.headers || {}, body: r.body || '' };
    F.res = null;
    F.fake = null;
  };
  function pickQ(id) {
    const q = F.queue.find(x => x.id === id);
    if (!q) return;
    F.pick = id;
    F.ed = { m: q.m, url: q.url, headers: { ...q.headers }, body: q.body };
    F.res = null;
    F.fake = null;
  }
  const headText = o => Object.entries(o || {}).map(([k, v]) => `${k}: ${v}`).join('\n');
  const parseHead = s => {
    const o = {};
    s.split('\n').forEach(l => {
      const i = l.indexOf(':', l.startsWith(':') ? 1 : 0);
      if (i > 0) o[l.slice(0, i).trim()] = l.slice(i + 1).trim();
    });
    return o;
  };
  const shown = s => {
    const d = document.createElement('div');
    d.innerHTML = `<textarea>${h(s)}</textarea>`;
    return d.firstChild.value;
  };
  function read(view) {
    if (!F.ed || !view) return;
    const line = $('[data-keep="fgline"]', view);
    const head = $('[data-keep="fghead"]', view);
    const body = $('[data-keep="fgbody"]', view);
    if (line) {
      const v = line.value.trim();
      const sp = v.indexOf(' ');
      F.ed.m = sp > 0 ? v.slice(0, sp).toUpperCase() : 'GET';
      F.ed.url = sp > 0 ? v.slice(sp + 1).trim() : v;
    }
    if (head) F.ed.headers = parseHead(head.value);
    if (body) F.ed.body = body.value;
  }

  V.forge = box => {
    const f = F.ed;
    const caught = F.pick && F.queue.find(q => q.id === F.pick);
    const res = F.res;
    const queue = F.queue.map(q => `<button class="fg-item caught${F.pick === q.id ? ' on' : ''}" data-caught="${h(q.id)}" title="${h(q.url)}">${lu('snowflake')}${h(q.m)} ${h((q.url.split('?')[0].split('/').pop() || D.hostOf(q.url)).slice(0, 40))}</button>`).join('');
    const ed = f
      ? `<div class="fg-ed"><div class="fg-col"><header>${caught ? 'Caught request' : 'Request'}<span class="sp"></span>${caught ? `<button class="dv-b solid" type="button" data-dv="fgcontinue" title="Let it go on with your changes">${lu('send')}Send on</button><button class="dv-b" type="button" data-dv="fgfulfill" title="Answer it yourself with a fake response">${lu('pencil')}Fake reply</button><button class="dv-b" type="button" data-dv="fgdrop" title="Fail the request">${lu('ban')}Drop</button>` : `<button class="dv-b solid" type="button" data-dv="fgsend" title="Send from Nisli, outside the page   Ctrl Enter"${F.sending ? ' disabled' : ''}>${lu('send')}${F.sending ? 'Sending…' : 'Send'}</button>`}</header><div class="dv-scroll"><div class="fg-line"><input class="dv-in" data-keep="fgline" value="${h(f.m + ' ' + f.url)}" spellcheck="false" style="padding:6px 12px;width:100%"></div><textarea class="fg-text" data-keep="fghead" spellcheck="false" placeholder="Headers, one per line">${h(headText(f.headers))}</textarea><header>Body</header><textarea class="fg-text" data-keep="fgbody" spellcheck="false" placeholder="No body">${h(f.body)}</textarea>${F.fake ? `<header>Fake response</header><textarea class="fg-text" data-keep="fgfake" spellcheck="false">${h(F.fake)}</textarea>` : ''}</div></div>
    <div class="fg-col"><header>Response<span class="sp"></span>${res && !res.error ? `<span class="sev ${res.status >= 400 ? 'h' : 'l'}">${res.status}</span> <span class="tk-c" style="padding:0 8px">${res.ms != null ? ms(res.ms) + ' · ' : ''}${kb((res.body || '').length)}</span>` : ''}<span class="seg2" style="margin-left:6px">${['curl', 'python', 'fetch'].map(x => `<button data-copyas="${x}" class="${F.copyAs === x ? 'on' : ''}">${x}</button>`).join('')}</span><button class="dv-b" type="button" data-dv="fgcopy" title="Copy the request">${lu('copy')}</button></header><div class="dv-scroll">${res ? res.error ? `<div class="empty">${lu('circle-alert')}<div>${h(res.error)}</div></div>` : `<div class="dv-kv"><h4>Headers</h4>${(res.headers || []).map(([k, v]) => `<div><b>${h(k)}</b><span>${h(v)}</span></div>`).join('')}</div><pre class="dv-raw big">${h(prettyText(res.body || ''))}</pre>` : `<div class="empty">${lu('send')}<div>${caught ? 'Change anything on the left, then send it on, fake a reply, or drop it.' : 'Send it to see the response here.<br>It goes out from Nisli itself, so CORS does not apply and nothing is hidden.'}</div></div>`}</div></div></div>`
      : `<div class="empty">${lu('hammer')}<div>Catch a live request and change it before it leaves,<br>or open any request from <b>Network</b> and send your own version.</div><div style="display:flex;gap:8px"><button class="dv-b solid" type="button" data-dv="catch">${lu('snowflake')}Catch requests</button><button class="dv-b" type="button" data-dv="fgblank">${lu('plus')}New request</button></div></div>`;
    const hist = F.hist.length ? `<div class="fg-q" style="border-top:1px solid var(--dv-line)">${F.hist.slice(-8).reverse().map((x, i) => `<button class="fg-item" data-hist="${F.hist.length - 1 - i}" title="${h(x.url)}"><span class="sev ${x.status >= 400 ? 'h' : 'l'}" style="margin-right:4px">${x.status || '!'}</span>${h(x.m)} ${h((x.url.split('?')[0].split('/').pop() || '/').slice(0, 30))}</button>`).join('')}</div>` : '';
    box.innerHTML = `<div class="forge"><div class="fg-q"><button class="fg-item${F.catching ? ' on' : ''}" data-dv="catch">${lu('snowflake')}${F.catching ? 'Catching' : 'Catch'}</button><label class="lbl-tog" title="Only catch fetch / XHR, let pages, images and scripts through"><input type="checkbox" data-fgapi${F.onlyApi ? ' checked' : ''}>API only</label>${F.queue.length > 1 ? `<button class="fg-item" data-dv="fgall">${lu('play')}Let all ${F.queue.length} go</button>` : ''}${queue}${F.catching && !F.queue.length ? `<span class="fg-item">${lu('snowflake')}Waiting for a request…</span>` : ''}<span style="flex:1"></span>${f ? `<button class="fg-item" data-dv="fgblank">${lu('plus')}New</button>` : ''}</div>
    ${ed}${hist}
    <details ${F.showRules ? 'open' : ''} style="border-top:1px solid hsl(var(--hue) 40% 92% / .06)"><summary style="padding:8px 12px;cursor:pointer;color:hsl(var(--hue) 18% 70%);font-size:12px">${lu('git-compare')} Match &amp; replace on every request (${F.rules.filter(r => r.on).length} on)</summary><div class="fg-rules">${F.rules.map((r, i) => `<div class="fg-rule"><button class="tog small" role="switch" aria-checked="${!!r.on}" data-rule="${i}"></button><select class="dv-sel" data-rw="${i}">${['header', 'url', 'body'].map(w => `<option${r.where === w ? ' selected' : ''}>${w}</option>`).join('')}</select><input data-rf="match" data-i="${i}" value="${h(r.match)}" placeholder="${r.where === 'header' ? 'Header: value' : 'text to find'}"><input data-rf="put" data-i="${i}" value="${h(r.put)}" placeholder="replace with"><button class="dv-b" type="button" data-delrule="${i}">${lu('trash')}</button></div>`).join('')}<button class="dv-b" type="button" data-dv="addrule" style="justify-self:start">${lu('git-compare')}Add rule</button></div></details></div>`;
  };
  function prettyText(t) {
    try {
      return JSON.stringify(JSON.parse(t), null, 2);
    } catch {
      return t;
    }
  }
  let lastQ = 0;
  function frost() {
    if (F.queue.length <= lastQ) return (lastQ = F.queue.length);
    lastQ = F.queue.length;
    const col = $('.fg-col', D.dev);
    if (!col || $('.frost', col)) return;
    const fr = document.createElement('div');
    fr.className = 'frost';
    fr.innerHTML = `${lu('snowflake')}<span>${lu('snowflake')}Caught</span>`;
    col.style.position = 'relative';
    col.append(fr);
    setTimeout(() => {
      fr.classList.add('thaw');
      setTimeout(() => fr.remove(), 600);
    }, 700);
  }
  D.after.forge = view => {
    view.addEventListener('click', e => {
      const c = e.target.closest('[data-caught]');
      if (c) {
        read(view);
        pickQ(c.dataset.caught);
        return D.paint();
      }
      const hb = e.target.closest('[data-hist]');
      if (hb) {
        const x = F.hist[Number(hb.dataset.hist)];
        F.pick = null;
        F.ed = { m: x.m, url: x.url, headers: { ...x.headers }, body: x.body };
        F.res = x.res;
        return D.paint();
      }
      const ca = e.target.closest('[data-copyas]');
      if (ca) {
        F.copyAs = ca.dataset.copyas;
        return D.paint();
      }
      const tg = e.target.closest('[data-rule]');
      if (tg) {
        const r = F.rules[Number(tg.dataset.rule)];
        r.on = !r.on;
        F.showRules = true;
        saveRules();
        return D.paint();
      }
      const del = e.target.closest('[data-delrule]');
      if (del) {
        F.rules.splice(Number(del.dataset.delrule), 1);
        F.showRules = true;
        saveRules();
        return D.paint();
      }
      const api = e.target.closest('[data-fgapi]');
      if (api) {
        F.onlyApi = api.checked;
        store.set('forge-api', F.onlyApi);
      }
    });
    view.addEventListener('input', e => {
      const f = e.target.closest('[data-rf]');
      if (f) {
        F.rules[Number(f.dataset.i)][f.dataset.rf] = f.value;
        saveRules();
      }
      if (e.target.dataset.keep && e.target.dataset.keep.startsWith('fg')) read(view);
      if (e.target.dataset.keep === 'fgfake') F.fake = e.target.value;
    });
    view.addEventListener('change', e => {
      const w = e.target.closest('[data-rw]');
      if (w) {
        F.rules[Number(w.dataset.rw)].where = w.value;
        saveRules();
        D.paint();
      }
    });
    view.addEventListener('keydown', e => {
      if (e.key === 'Enter' && (e.ctrlKey || e.metaKey)) {
        e.preventDefault();
        read(view);
        if (F.pick) A.fgcontinue();
        else A.fgsend();
      }
    });
    const d = $('details', view);
    if (d) d.addEventListener('toggle', () => (F.showRules = d.open));
  };
  function saveRules() {
    store.set('forge-rules', F.rules);
    clearTimeout(F._rt);
    F._rt = setTimeout(sync, 200);
  }
  const view = () => $('.dv-view[data-v="forge"]', D.dev);
  A.catch = async () => {
    F.catching = !F.catching;
    await sync();
    D.toast(F.catching ? `Catching ${F.onlyApi ? 'fetch / XHR' : 'every'} request` : 'Catching off');
    if (st.view === 'forge' || F.catching) D.open('forge');
    else D.paint();
  };
  A.fgblank = () => {
    F.pick = null;
    F.ed = { m: 'GET', url: st.target ? st.target.url : 'https://', headers: {}, body: '' };
    F.res = null;
    F.fake = null;
    D.paint();
  };
  A.addrule = () => {
    F.rules.push({ on: true, where: 'header', match: '', put: '' });
    F.showRules = true;
    saveRules();
    D.paint();
  };
  function done(id) {
    F.queue = F.queue.filter(q => q.id !== id);
    F.pick = null;
    F.ed = null;
    F.fake = null;
    if (F.queue[0]) pickQ(F.queue[0].id);
    D.paint();
  }
  A.fgcontinue = async () => {
    read(view());
    const q = F.pick;
    if (!q) return;
    if (F.fake != null && F.fake.trim()) return A.fgfulfill();
    const it = F.queue.find(x => x.id === q);
    const e = await CDP.send('Fetch.continueRequest', { requestId: q, url: F.ed.url, method: F.ed.m, headers: toList(F.ed.headers), postData: F.ed.body !== shown(it.orig) ? b64(F.ed.body) : undefined }).then(() => null, x => x);
    if (e && !/InterceptionId/.test(e.message)) return D.toast(e.message);
    D.toast(e ? 'That request already timed out' : 'Sent on');
    done(q);
  };
  A.fgfulfill = async () => {
    read(view());
    if (F.fake == null) {
      F.fake = 'HTTP 200\ncontent-type: application/json\n\n{"ok": true}';
      return D.paint();
    }
    const [head, ...rest] = F.fake.split(/\n\s*\n/);
    const lines = head.split('\n');
    const code = Number((lines[0].match(/\d{3}/) || [200])[0]);
    const hdr = parseHead(lines.slice(1).join('\n'));
    const e = await CDP.send('Fetch.fulfillRequest', { requestId: F.pick, responseCode: code, responseHeaders: toList(hdr), body: b64(rest.join('\n\n')) }).then(() => null, x => x);
    if (e && !/InterceptionId/.test(e.message)) return D.toast(e.message);
    D.toast(e ? 'That request already timed out' : `Answered with a fake ${code}`);
    done(F.pick);
  };
  A.fgdrop = async () => {
    await CDP.try('Fetch.failRequest', { requestId: F.pick, errorReason: 'Aborted' });
    D.toast('Dropped');
    done(F.pick);
  };
  A.fgall = async () => {
    for (const q of F.queue) await release(q);
    F.queue = [];
    F.pick = null;
    F.ed = null;
    D.paint();
  };
  A.fgsend = () => {
    read(view());
    if (!F.ed || !/^https?:\/\//i.test(F.ed.url)) return D.toast('Use a full http(s) URL');
    F.sending = true;
    F.key = String(Date.now());
    F.t = performance.now();
    CDP.shell('send', { key: F.key, method: F.ed.m, url: F.ed.url, headers: F.ed.headers, body: F.ed.body });
    D.paint();
  };
  D.sent = m => {
    if (m.key !== F.key) return;
    F.sending = false;
    F.res = m.error ? { error: m.error } : { status: m.status, headers: m.headers, body: m.body, ms: m.ms || performance.now() - F.t };
    if (!m.error) F.hist.push({ m: F.ed.m, url: F.ed.url, headers: { ...F.ed.headers }, body: F.ed.body, status: m.status, res: F.res });
    if (F.hist.length > 30) F.hist.shift();
    D.paint();
  };
  A.fgcopy = () => {
    read(view());
    const r = { m: F.ed.m, url: F.ed.url, rq: F.ed.headers, raw: F.ed.headers, post: F.ed.body };
    D.copy(F.copyAs === 'python' ? D.toPy(r) : F.copyAs === 'fetch' ? D.toFetch(r) : D.toCurl(r), F.copyAs);
  };
  const prevBadge = D.badge;
  D.badge = id => (id === 'forge' ? F.queue.length : prevBadge ? prevBadge(id) : 0);
})();
