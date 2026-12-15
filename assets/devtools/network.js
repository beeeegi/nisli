(() => {
  'use strict';
  const { st, h, lu, $, $$, views: V, acts: A, kb, ms, store } = D;
  const N = { list: [], by: new Map(), f: 'all', q: '', sel: null, tab: 'headers', preserve: store.get('preserve-net', false), nocache: false, throttle: 'none', blocked: [], dcl: null, load: null, t0: null, bodies: new Map(), posts: new Map(), early: new Map(), recording: true };
  D.N = N;
  const MAX = 3000;
  const KIND = { XHR: 'xhr', Fetch: 'xhr', Script: 'js', Stylesheet: 'css', Image: 'img', Media: 'media', Font: 'font', Document: 'doc', WebSocket: 'ws', EventSource: 'xhr', Manifest: 'other', Ping: 'other', Preflight: 'other', Other: 'other', TextTrack: 'other', SignedExchange: 'other', CSPViolationReport: 'other' };
  const FILTERS = [['all', 'All'], ['xhr', 'Fetch/XHR'], ['doc', 'Doc'], ['js', 'JS'], ['css', 'CSS'], ['img', 'Img'], ['media', 'Media'], ['font', 'Font'], ['ws', 'WS'], ['other', 'Other']];
  const THROTTLE = { none: null, fast4g: { latency: 60, downloadThroughput: 9000 * 128, uploadThroughput: 1500 * 128 }, slow4g: { latency: 150, downloadThroughput: 1600 * 128, uploadThroughput: 750 * 128 }, '3g': { latency: 300, downloadThroughput: 500 * 128, uploadThroughput: 300 * 128 }, offline: { offline: true, latency: 0, downloadThroughput: 0, uploadThroughput: 0 } };

  const pageHost = () => D.hostOf(st.target ? st.target.url : '');
  function entry(id) {
    return N.by.get(id);
  }
  function add(e) {
    N.list.push(e);
    N.by.set(e.id, e);
    if (N.list.length > MAX) {
      const gone = N.list.splice(0, N.list.length - MAX);
      gone.forEach(x => N.by.get(x.id) === x && N.by.delete(x.id));
    }
    if (N.t0 == null) N.t0 = e.t0;
    D.soon(['network', 'endpoints']);
  }
  const hdrs = o => {
    const out = {};
    for (const k in o || {}) out[k.toLowerCase()] = o[k];
    return out;
  };
  CDP.on('Network.requestWillBeSent', p => {
    if (!N.recording) return;
    const old = entry(p.requestId);
    if (old && p.redirectResponse) {
      const r = p.redirectResponse;
      Object.assign(old, { st: r.status, stText: r.statusText, rs: hdrs(r.headers), mime: r.mimeType, done: true, t1: p.timestamp, redirected: true });
      N.by.delete(p.requestId);
    }
    let path = p.request.url;
    try {
      const u = new URL(p.request.url);
      path = u.pathname + u.search;
    } catch {}
    add({
      id: p.requestId,
      url: p.request.url + (p.request.urlFragment || ''),
      path,
      host: D.hostOf(p.request.url),
      m: p.request.method,
      rq: hdrs(p.request.headers),
      post: p.request.postData || null,
      hasPost: !!p.request.hasPostData,
      type: p.type || 'Other',
      kind: KIND[p.type] || 'other',
      t0: p.timestamp,
      wall: p.wallTime,
      init: p.initiator,
      frame: p.frameId,
      main: p.type === 'Document' && p.frameId === N.mainFrame,
      size: 0,
      fresh: true,
    });
    const x = N.early.get(p.requestId);
    if (x) {
      const e = entry(p.requestId);
      e.raw = hdrs(x.headers);
      e.cookies = (x.associatedCookies || []).filter(c => !c.blockedReasons || !c.blockedReasons.length).map(c => c.cookie);
      N.early.delete(p.requestId);
    }
  });
  CDP.on('Network.requestWillBeSentExtraInfo', p => {
    const e = entry(p.requestId);
    if (e) {
      e.raw = hdrs(p.headers);
      e.cookies = (p.associatedCookies || []).filter(c => !c.blockedReasons || !c.blockedReasons.length).map(c => c.cookie);
    } else if (N.recording) N.early.set(p.requestId, p);
  });
  CDP.on('Network.responseReceived', p => {
    const e = entry(p.requestId);
    if (!e) return;
    const r = p.response;
    Object.assign(e, { st: r.status, stText: r.statusText, rs: hdrs(r.headers), mime: r.mimeType, ip: r.remoteIPAddress, port: r.remotePort, proto: r.protocol, sec: r.securityDetails, secState: r.securityState, cache: r.fromDiskCache ? 'disk' : r.fromServiceWorker ? 'service worker' : r.fromPrefetchCache ? 'prefetch' : '', timing: r.timing, enc: r.encodedDataLength });
    if (p.type) {
      e.type = p.type;
      e.kind = KIND[p.type] || e.kind;
    }
    D.soon(['network', 'xray']);
  });
  CDP.on('Network.responseReceivedExtraInfo', p => {
    const e = entry(p.requestId);
    if (!e) return;
    e.rawRs = hdrs(p.headers);
    e.setCookies = (p.headers['set-cookie'] || p.headers['Set-Cookie'] || '').split('\n').filter(Boolean);
    e.blockedCookies = p.blockedCookies || [];
  });
  CDP.on('Network.requestServedFromCache', p => {
    const e = entry(p.requestId);
    if (e) e.cache = 'memory';
  });
  CDP.on('Network.dataReceived', p => {
    const e = entry(p.requestId);
    if (e) e.res = (e.res || 0) + p.dataLength;
  });
  CDP.on('Network.loadingFinished', p => {
    const e = entry(p.requestId);
    if (!e) return;
    e.done = true;
    e.t1 = p.timestamp;
    e.size = p.encodedDataLength;
    D.soon(['network', 'endpoints', 'xray']);
  });
  CDP.on('Network.loadingFailed', p => {
    N.early.delete(p.requestId);
    const e = entry(p.requestId);
    if (!e) return;
    e.done = true;
    e.failed = p.blockedReason ? `blocked: ${p.blockedReason}` : p.canceled ? 'canceled' : p.errorText;
    e.t1 = p.timestamp;
    D.soon('network');
  });
  CDP.on('Network.webSocketCreated', p => {
    add({ id: p.requestId, url: p.url, path: p.url, host: D.hostOf(p.url), m: 'GET', rq: {}, type: 'WebSocket', kind: 'ws', t0: N.list.length ? N.list[N.list.length - 1].t0 : 0, init: p.initiator, size: 0, ws: true });
  });
  CDP.on('Network.webSocketHandshakeResponseReceived', p => {
    const e = entry(p.requestId);
    if (e) Object.assign(e, { st: p.response.status, stText: p.response.statusText, rs: hdrs(p.response.headers) });
  });
  CDP.on('Network.webSocketClosed', p => {
    const e = entry(p.requestId);
    if (e) {
      e.done = true;
      e.t1 = p.timestamp;
    }
  });
  CDP.on('Page.frameNavigated', p => {
    if (p.frame.parentId) return;
    N.mainFrame = p.frame.id;
  });
  CDP.on('Page.frameStartedLoading', p => {
    if (p.frameId !== N.mainFrame && N.mainFrame) return;
    if (!N.preserve) {
      const keep = N.list.filter(e => e.type === 'Document' && !e.done);
      N.list = keep;
      N.by = new Map(keep.map(e => [e.id, e]));
      N.bodies.clear();
      N.early.clear();
      N.sel = null;
      N.t0 = keep.length ? keep[0].t0 : null;
    }
    N.dcl = N.load = null;
    D.soon('network');
  });
  CDP.on('Page.domContentEventFired', p => {
    N.dcl = p.timestamp;
    D.soon('network');
  });
  CDP.on('Page.loadEventFired', p => {
    N.load = p.timestamp;
    D.soon('network');
  });

  D.resets.push(() => {
    N.list = [];
    N.by.clear();
    N.sel = null;
    N.bodies.clear();
    N.early.clear();
    N.t0 = null;
    N.dcl = N.load = null;
    N.blocked = [];
    N.throttle = 'none';
    N.nocache = false;
  });
  D.inits.push(async () => {
    await CDP.try('Network.enable', { maxPostDataSize: 65536, maxResourceBufferSize: 20000000, maxTotalBufferSize: 100000000 });
    await CDP.try('Page.enable');
    const tree = await CDP.try('Page.getFrameTree');
    if (tree) N.mainFrame = tree.frameTree.frame.id;
    D.cleanup('network', [{ method: 'Network.setBlockedURLs', params: { urls: [] } }, { method: 'Network.setCacheDisabled', params: { cacheDisabled: false } }, { method: 'Network.emulateNetworkConditions', params: { offline: false, latency: 0, downloadThroughput: -1, uploadThroughput: -1 } }]);
  });
  D.reqs = () => N.list;
  D.mainDoc = () => N.list.findLast(e => e.type === 'Document' && e.frame === N.mainFrame && e.st && !e.redirected) || N.list.findLast(e => e.type === 'Document' && e.st && !e.redirected);

  async function body(e) {
    if (N.bodies.has(e.id)) return N.bodies.get(e.id);
    N.bodies.set(e.id, null);
    const r = await CDP.try('Network.getResponseBody', { requestId: e.id });
    const b = r ? { text: r.body, b64: r.base64Encoded } : { text: '', b64: false, none: true };
    N.bodies.set(e.id, b);
    D.soon('network');
    return b;
  }
  D.bodyOf = body;
  async function postOf(e) {
    if (e.post != null || !e.hasPost) return e.post;
    if (N.posts.has(e.id)) return N.posts.get(e.id);
    const r = await CDP.try('Network.getRequestPostData', { requestId: e.id });
    const v = r ? r.postData : '';
    N.posts.set(e.id, v);
    e.post = v;
    D.soon('network');
    return v;
  }

  const nameOf = e => {
    if (e.ws) return e.url.replace(/^wss?:\/\//, '');
    const p = e.path.split('?')[0].split('/').filter(Boolean).pop();
    return p || e.host + '/';
  };
  function match(e) {
    if (N.f !== 'all' && e.kind !== N.f) return false;
    const q = N.q.trim().toLowerCase();
    if (!q) return true;
    return q.split(/\s+/).every(t => {
      const neg = t.startsWith('-') && t.length > 1;
      const x = neg ? t.slice(1) : t;
      let ok;
      if (x.startsWith('status:')) ok = String(e.st || '').startsWith(x.slice(7));
      else if (x.startsWith('method:')) ok = e.m.toLowerCase() === x.slice(7);
      else if (x.startsWith('domain:')) ok = e.host.includes(x.slice(7));
      else if (x.startsWith('mime:')) ok = (e.mime || '').includes(x.slice(5));
      else ok = e.url.toLowerCase().includes(x);
      return neg ? !ok : ok;
    });
  }
  function rowsHTML(rows) {
    const t0 = N.t0 || 0;
    const end = Math.max(0.001, ...rows.map(e => (e.t1 || e.t0) - t0));
    const ph = pageHost();
    return rows
      .map(e => {
        const left = ((e.t0 - t0) / end) * 100;
        const w = Math.max(0.6, (((e.t1 || e.t0 + 0.01) - e.t0) / end) * 100);
        const bad = e.failed || e.st >= 400;
        const third = ph && e.host && !e.host.endsWith(ph.replace(/^www\./, ''));
        const status = e.failed ? `<span title="${h(e.failed)}">${h(e.failed.length > 18 ? '(failed)' : e.failed)}</span>` : e.st ? e.st : e.ws ? '101' : '<span class="tk-c">…</span>';
        return `<tr data-net="${h(e.id)}" class="${bad ? 'bad' : ''}${third ? ' third' : ''}${N.sel === e.id ? ' sel' : ''}${e.fresh ? ' new' : ''}"><td title="${h(e.url)}"><span class="m-${e.m.toLowerCase()}">${e.m === 'GET' ? '' : h(e.m) + ' '}</span>${h(nameOf(e))}${e.path.includes('?') ? '<span class="tk-c">?…</span>' : ''}</td><td class="st">${status}</td><td class="u">${h(e.type === 'Fetch' ? 'fetch' : e.type === 'XHR' ? 'xhr' : e.type.toLowerCase())}</td><td>${e.cache ? `<span class="tk-c">${h(e.cache)}</span>` : e.done ? kb(e.size) : ''}</td><td class="u">${e.t1 ? ms((e.t1 - e.t0) * 1000) : ''}</td><td><div class="wf"><i class="${e.m !== 'GET' ? 'x' : ''}" style="left:${left}%;width:${w}%"></i></div></td></tr>`;
      })
      .join('');
  }
  V.network = box => {
    const rows = N.list.filter(match).slice(-1500);
    N.list.forEach(e => (e.fresh = false));
    const sel = N.sel && N.by.get(N.sel);
    const total = N.list.reduce((a, e) => a + (e.size || 0), 0);
    const t0 = N.t0 || 0;
    const fin = Math.max(0, ...N.list.map(e => e.t1 || 0));
    box.innerHTML = `<div class="dv-tools"><button class="dv-b${N.recording ? ' on' : ''}" type="button" data-dv="netrec" title="${N.recording ? 'Stop recording' : 'Record'}">${lu('circle-dot')}</button><button class="dv-b" type="button" data-dv="clearnet" title="Clear">${lu('trash')}</button><div class="dv-find" style="max-width:220px">${lu('search')}<input data-keep="netq" data-find type="text" placeholder="Filter  status:404 method:post -cdn" value="${h(N.q)}" spellcheck="false"></div><label class="lbl-tog" title="Keep requests when the page navigates"><input type="checkbox" data-netpres${N.preserve ? ' checked' : ''}>Preserve</label><label class="lbl-tog" title="Turn the browser cache off while DevTools is open"><input type="checkbox" data-netcache${N.nocache ? ' checked' : ''}>No cache</label><select class="dv-sel" data-throttle title="Simulate a slower connection">${[['none', 'No throttling'], ['fast4g', 'Fast 4G'], ['slow4g', 'Slow 4G'], ['3g', '3G'], ['offline', 'Offline']].map(([k, l]) => `<option value="${k}"${N.throttle === k ? ' selected' : ''}>${l}</option>`).join('')}</select>${N.blocked.length ? `<button class="dv-b on" type="button" data-dv="netunblock" title="Blocked: ${h(N.blocked.join(', '))}">${lu('ban')}${N.blocked.length}</button>` : ''}<button class="dv-b${D.F && D.F.catching ? ' on' : ''}" type="button" data-dv="catch" title="Catch requests in Forge">${lu('snowflake')}Catch</button></div><div class="dv-tools" style="min-height:30px"><div class="dv-chips">${FILTERS.map(([k, l]) => `<button class="dv-chip${N.f === k ? ' on' : ''}" data-nf="${k}">${l}</button>`).join('')}</div></div>
    <div class="dv-split"><div class="dv-scroll" data-netscroll><table class="dv-table"><colgroup><col style="width:34%"><col style="width:10%"><col style="width:10%"><col style="width:11%"><col style="width:10%"><col></colgroup><thead><tr><th>Name</th><th>Status</th><th>Type</th><th>Size</th><th>Time</th><th>Waterfall</th></tr></thead><tbody>${rowsHTML(rows)}</tbody></table>${rows.length ? '' : `<div class="empty">${lu('activity')}<div>${N.list.length ? 'No requests match the filter.' : 'Recording. Reload the page to see everything it loads.'}</div>${N.list.length ? '' : '<button class="dv-b solid" type="button" data-dv="netreload">' + lu('rotate-cw') + 'Reload page</button>'}</div>`}</div>${sel ? detail(sel) : ''}</div><div class="net-bar"><span>${N.list.length} requests</span><span>${kb(total)} transferred</span>${fin ? `<span>Finish ${ms((fin - t0) * 1000)}</span>` : ''}${N.dcl ? `<span style="color:hsl(205 62% 76%)">DOMContentLoaded ${ms((N.dcl - t0) * 1000)}</span>` : ''}${N.load ? `<span style="color:var(--sev-h)">Load ${ms((N.load - t0) * 1000)}</span>` : ''}</div>`;
  };
  function kv(o) {
    const keys = Object.keys(o || {}).sort();
    if (!keys.length) return '<div><b>—</b><span></span></div>';
    return keys.map(k => `<div><b>${h(k)}</b><span>${h(String(o[k]))}</span></div>`).join('');
  }
  function headersPane(e) {
    const gen = { 'Request URL': e.url, 'Request method': e.m, 'Status code': e.failed ? e.failed : `${e.st || '…'} ${e.stText || ''}`, 'Remote address': e.ip ? `${e.ip}:${e.port}` : '', Protocol: e.proto || '', 'Served from': e.cache || 'network', 'Referrer policy': (e.rq['referer'] && '') || '' };
    Object.keys(gen).forEach(k => !gen[k] && delete gen[k]);
    const sec = e.sec ? `<h4>Connection</h4>${kv({ Protocol: e.sec.protocol, Cipher: e.sec.cipher, 'Key exchange': e.sec.keyExchange + (e.sec.keyExchangeGroup ? ' / ' + e.sec.keyExchangeGroup : ''), Issuer: e.sec.issuer, 'Valid until': new Date(e.sec.validTo * 1000).toISOString().slice(0, 10), Subject: e.sec.subjectName })}` : '';
    return `<div class="dv-kv"><h4>General</h4>${kv(gen)}<h4>Response headers</h4>${kv(e.rawRs || e.rs)}<h4>Request headers${e.raw ? '' : ' (provisional)'}</h4>${kv(e.raw || e.rq)}${sec}</div>`;
  }
  function payloadPane(e) {
    let q = {};
    try {
      new URL(e.url).searchParams.forEach((v, k) => (q[k] = q[k] != null ? q[k] + ', ' + v : v));
    } catch {}
    const p = e.post != null ? e.post : e.hasPost ? (postOf(e), null) : null;
    let bodyHtml = '';
    if (p != null && p !== '') {
      const ct = (e.rq['content-type'] || '').toLowerCase();
      if (ct.includes('x-www-form-urlencoded')) {
        const o = {};
        new URLSearchParams(p).forEach((v, k) => (o[k] = v));
        bodyHtml = `<h4>Form data</h4>${kv(o)}`;
      } else bodyHtml = `<h4>Request body</h4></div><pre class="dv-raw">${h(prettyText(p))}</pre><div class="dv-kv">`;
    } else if (e.hasPost) bodyHtml = '<h4>Request body</h4><div><b>…</b><span></span></div>';
    return `<div class="dv-kv">${Object.keys(q).length ? `<h4>Query string</h4>${kv(q)}` : ''}${bodyHtml}${!Object.keys(q).length && !bodyHtml ? '<h4>No payload</h4>' : ''}</div>`;
  }
  function prettyText(t) {
    try {
      return JSON.stringify(JSON.parse(t), null, 2);
    } catch {
      return t;
    }
  }
  function responsePane(e, preview) {
    if (e.ws) return `<div class="scan-note">WebSocket messages are in the <b>Tap</b> panel.</div>`;
    const b = N.bodies.get(e.id);
    if (b === undefined) {
      body(e);
      return '<div class="scan-note">Loading…</div>';
    }
    if (b === null) return '<div class="scan-note">Loading…</div>';
    if (b.none) return '<div class="scan-note">No response body is available (redirect, failed, or evicted).</div>';
    if (preview && /^image\//.test(e.mime || '')) return `<div style="padding:14px"><img alt="" style="max-width:100%;max-height:340px;background:repeating-conic-gradient(#0002 0 25%,transparent 0 50%) 0 0/14px 14px" src="data:${h(e.mime)};base64,${b.b64 ? b.text : btoa(unescape(encodeURIComponent(b.text)))}"></div>`;
    const text = b.b64 ? (/(json|text|javascript|xml|html|css)/.test(e.mime || '') ? safeAtob(b.text) : `(${kb(b.text.length * 0.75)} binary)`) : b.text;
    if (preview && /json/.test(e.mime || '')) {
      try {
        return `<div class="dv-con" style="overflow:visible"><div class="r"><span class="msg">${jsonTree(JSON.parse(text), 0)}</span></div></div>`;
      } catch {}
    }
    return `<pre class="dv-raw big">${h(text.length > 400000 ? text.slice(0, 400000) + '\n… (cut, copy to see everything)' : preview ? prettyText(text) : text)}</pre>`;
  }
  const safeAtob = s => {
    try {
      return decodeURIComponent(escape(atob(s)));
    } catch {
      try {
        return atob(s);
      } catch {
        return s;
      }
    }
  };
  function jsonTree(v, d) {
    if (v === null) return '<span class="vu">null</span>';
    if (typeof v === 'string') return `<span class="vs">"${h(v.length > 300 ? v.slice(0, 300) + '…' : v)}"</span>`;
    if (typeof v === 'number') return `<span class="vn">${v}</span>`;
    if (typeof v === 'boolean') return `<span class="vb">${v}</span>`;
    const arr = Array.isArray(v);
    const keys = Object.keys(v);
    if (d > 6 || keys.length > 300) return `<span>${arr ? `Array(${v.length})` : '{…}'}</span>`;
    return `${arr ? '[' : '{'}<div class="tree">${keys.map(k => `<div><span class="okey">${h(k)}</span>: ${jsonTree(v[k], d + 1)}</div>`).join('')}</div>${arr ? ']' : '}'}`;
  }
  function cookiesPane(e) {
    const sent = (e.cookies || []).map(c => `<tr><td>${h(c.name)}</td><td title="${h(c.value)}">${h(c.value)}</td><td class="u">${h(c.domain)}</td><td class="st">${[c.httpOnly ? 'HttpOnly' : '', c.secure ? 'Secure' : '', c.sameSite ? 'SameSite=' + c.sameSite : ''].filter(Boolean).join(' ')}</td></tr>`).join('');
    const set = (e.setCookies || []).map(l => {
      const [kv0, ...attrs] = l.split(/;\s*/);
      const i = kv0.indexOf('=');
      return `<tr><td>${h(kv0.slice(0, i))}</td><td title="${h(kv0.slice(i + 1))}">${h(kv0.slice(i + 1))}</td><td class="u"></td><td class="${/httponly/i.test(l) ? '' : 'st'}">${h(attrs.join('; '))}</td></tr>`;
    }).join('');
    return `<table class="dv-table"><colgroup><col style="width:22%"><col><col style="width:18%"><col style="width:26%"></colgroup><thead><tr><th colspan="4">Sent with the request</th></tr></thead><tbody>${sent || '<tr><td colspan="4" class="u">None</td></tr>'}</tbody></table><table class="dv-table" style="margin-top:10px"><colgroup><col style="width:22%"><col><col style="width:18%"><col style="width:26%"></colgroup><thead><tr><th colspan="4">Set by the response</th></tr></thead><tbody>${set || '<tr><td colspan="4" class="u">None</td></tr>'}</tbody></table>`;
  }
  function timingPane(e) {
    const t = e.timing;
    if (!t) return `<div class="scan-note">${e.cache ? 'Served from ' + e.cache + ', no network timing.' : 'No timing yet.'}</div>`;
    const seg = (a, b) => (a >= 0 && b >= 0 ? b - a : 0);
    const parts = [['Queued', (t.requestTime - e.t0) * 1000], ['DNS lookup', seg(t.dnsStart, t.dnsEnd)], ['Connecting', seg(t.connectStart, t.connectEnd) - seg(t.sslStart, t.sslEnd)], ['TLS', seg(t.sslStart, t.sslEnd)], ['Sending', seg(t.sendStart, t.sendEnd)], ['Waiting for server', seg(t.sendEnd, t.receiveHeadersEnd != null ? t.receiveHeadersEnd : t.receiveHeadersStart)], ['Downloading', e.t1 ? (e.t1 - t.requestTime) * 1000 - (t.receiveHeadersEnd || 0) : 0]].filter(p => p[1] > 0.05);
    const total = parts.reduce((a, p) => a + p[1], 0) || 1;
    let acc = 0;
    return `<div class="dv-kv">${parts.map(([k, v]) => { const l = (acc / total) * 100; acc += v; return `<div style="grid-template-columns:150px 1fr 70px;align-items:center"><b>${k}</b><span style="position:relative;height:8px;border-radius:4px;background:var(--dv-lift)"><i style="position:absolute;top:0;bottom:0;left:${l}%;width:${Math.max(0.8, (v / total) * 100)}%;border-radius:4px;background:${k === 'Waiting for server' ? 'hsl(150 40% 60%)' : k === 'Downloading' ? 'hsl(205 60% 66%)' : 'var(--accent)'}"></i></span><span style="text-align:right">${ms(v)}</span></div>`; }).join('')}<div style="grid-template-columns:150px 1fr 70px"><b>Total</b><span></span><span style="text-align:right">${ms(total)}</span></div></div>`;
  }
  function detail(e) {
    const tabs = [['headers', 'Headers'], ['payload', 'Payload'], ['preview', 'Preview'], ['response', 'Response'], ['cookies', 'Cookies'], ['timing', 'Timing']];
    const tab = N.tab;
    const body_ = tab === 'headers' ? headersPane(e) : tab === 'payload' ? payloadPane(e) : tab === 'preview' ? responsePane(e, true) : tab === 'response' ? responsePane(e, false) : tab === 'cookies' ? cookiesPane(e) : timingPane(e);
    return `<div class="dv-detail"><div class="dv-tabs">${tabs.map(([k, l]) => `<button class="dv-tab${tab === k ? ' on' : ''}" data-nt="${k}">${l}</button>`).join('')}<span style="flex:1"></span>${e.kind === 'xhr' ? `<button class="dv-b" type="button" data-dv="netreplay" title="Send it again">${lu('redo')}</button>` : ''}<button class="dv-b" type="button" data-dv="forgefrom" title="Edit and send in Forge">${lu('hammer')}</button><button class="dv-b" type="button" data-dv="netcopy" title="Copy as…">${lu('copy')}</button><button class="dv-b" type="button" data-dv="pinnet" title="Pin to Notes">${lu('pin')}</button><button class="dv-b" type="button" data-dv="netclose" title="Close">${lu('x')}</button></div><div class="dv-scroll" data-keepscroll>${body_}</div></div>`;
  }
  const sq = s => `'${String(s).replace(/'/g, `'\\''`)}'`;
  const headersFor = e => {
    const src = e.raw || e.rq;
    const out = {};
    for (const k in src) if (!k.startsWith(':')) out[k] = src[k];
    return out;
  };
  D.toCurl = e => `curl ${sq(e.url)}${e.m !== 'GET' ? ` \\\n  -X ${sq(e.m)}` : ''}${Object.entries(headersFor(e)).map(([k, v]) => ` \\\n  -H ${sq(k + ': ' + v)}`).join('')}${e.post ? ` \\\n  --data-raw ${sq(e.post)}` : ''}`;
  D.toFetch = e => `fetch(${JSON.stringify(e.url)}, {\n  method: ${JSON.stringify(e.m)},\n  headers: ${JSON.stringify(headersFor(e), null, 2).replace(/\n/g, '\n  ')},${e.post ? `\n  body: ${JSON.stringify(e.post)},` : ''}\n  credentials: "include"\n});`;
  D.toPy = e => `import requests\n\nr = requests.${e.m.toLowerCase()}(\n    ${JSON.stringify(e.url)},\n    headers=${JSON.stringify(headersFor(e), null, 4).replace(/\n/g, '\n    ')},${e.post ? `\n    data=${JSON.stringify(e.post)},` : ''}\n)\nprint(r.status_code, r.text[:500])`;
  function copyMenu(e, x, y) {
    D.menu(
      [
        ['Copy URL', '', () => D.copy(e.url, 'URL')],
        ['Copy as cURL', '', () => D.copy(D.toCurl(e), 'cURL')],
        ['Copy as fetch', '', () => D.copy(D.toFetch(e), 'fetch')],
        ['Copy as Python', '', () => D.copy(D.toPy(e), 'Python')],
        ['Copy response', '', async () => {
          const b = await body(e);
          D.copy(b.b64 ? safeAtob(b.text) : b.text, 'Response');
        }],
        ['Copy request headers', '', () => D.copy(Object.entries(e.raw || e.rq).map(([k, v]) => `${k}: ${v}`).join('\n'), 'Headers')],
        ['Copy response headers', '', () => D.copy(Object.entries(e.rawRs || e.rs || {}).map(([k, v]) => `${k}: ${v}`).join('\n'), 'Headers')],
        '-',
        ['Open in a new tab', '', () => CDP.shell('open', { url: e.url }), e.m !== 'GET'],
        ['Send again', '', () => replay(e), e.kind !== 'xhr'],
        ['Edit in Forge', '', () => toForge(e)],
        '-',
        ['Block this URL', '', () => block(e.url.split('?')[0])],
        ['Block this domain', '', () => block('*' + e.host + '*')],
        '-',
        ['Pin to Notes', '', () => pin(e)],
      ],
      x,
      y,
    );
  }
  async function block(pattern) {
    if (!N.blocked.includes(pattern)) N.blocked.push(pattern);
    await CDP.try('Network.setBlockedURLs', { urls: N.blocked });
    D.testing('Blocking', true);
    D.toast(`Blocking ${pattern}`);
    D.paint();
  }
  async function replay(e) {
    await CDP.try('Network.replayXHR', { requestId: e.id });
    D.toast('Sent again');
  }
  function toForge(e) {
    if (D.toForge) D.toForge({ m: e.m, url: e.url, headers: headersFor(e), body: e.post || '' });
    D.open('forge');
  }
  function pin(e) {
    D.addNote({ sev: e.st >= 400 || e.failed ? 'm' : 'i', title: `${e.m} ${e.path.split('?')[0]}`, detail: `${e.st || e.failed || ''} · ${e.host}`, cat: 'Network', curl: D.toCurl(e) });
  }
  D.after.network = box => {
    const sc = $('[data-netscroll]', box);
    if (sc && !N.sel && N.stick !== false) sc.scrollTop = sc.scrollHeight;
    if (sc) sc.addEventListener('scroll', () => (N.stick = sc.scrollTop + sc.clientHeight >= sc.scrollHeight - 10));
    box.addEventListener('click', e => {
      const nf = e.target.closest('[data-nf]');
      if (nf) {
        N.f = nf.dataset.nf;
        return D.paint();
      }
      const nt = e.target.closest('[data-nt]');
      if (nt) {
        N.tab = nt.dataset.nt;
        return D.paint();
      }
      const tr = e.target.closest('tr[data-net]');
      if (tr) {
        N.sel = N.sel === tr.dataset.net ? null : tr.dataset.net;
        N.stick = false;
        return D.paint();
      }
      const pr = e.target.closest('[data-netpres]');
      if (pr) {
        N.preserve = pr.checked;
        store.set('preserve-net', N.preserve);
      }
      const nc = e.target.closest('[data-netcache]');
      if (nc) {
        N.nocache = nc.checked;
        CDP.try('Network.setCacheDisabled', { cacheDisabled: N.nocache });
        D.toast(N.nocache ? 'Cache off while DevTools is open' : 'Cache on');
      }
    });
    box.addEventListener('contextmenu', e => {
      const tr = e.target.closest('tr[data-net]');
      if (!tr) return;
      e.preventDefault();
      const en = N.by.get(tr.dataset.net);
      if (en) copyMenu(en, e.clientX, e.clientY);
    });
    const th = $('[data-throttle]', box);
    th.addEventListener('change', async () => {
      N.throttle = th.value;
      const c = THROTTLE[N.throttle];
      await CDP.try('Network.emulateNetworkConditions', c ? { offline: false, ...c } : { offline: false, latency: 0, downloadThroughput: -1, uploadThroughput: -1 });
      if (!c) CDP.shell('rechoke');
      D.testing('Throttling', !!c);
      D.toast(c ? `Simulating ${th.options[th.selectedIndex].text}` : 'Throttling off');
    });
    const q = $('[data-keep="netq"]', box);
    q.addEventListener('input', () => {
      N.q = q.value;
      clearTimeout(N._qt);
      N._qt = setTimeout(() => D.paint(), 120);
    });
  };
  A.clearnet = () => {
    N.list = [];
    N.by.clear();
    N.sel = null;
    N.bodies.clear();
    N.early.clear();
    N.t0 = null;
    D.paint();
  };
  A.netrec = async () => {
    N.recording = !N.recording;
    D.toast(N.recording ? 'Recording' : 'Recording paused');
    D.paint();
  };
  A.netreload = () => CDP.try('Page.reload', { ignoreCache: N.nocache });
  A.netunblock = async () => {
    N.blocked = [];
    await CDP.try('Network.setBlockedURLs', { urls: [] });
    D.testing('Blocking', false);
    D.toast('Nothing blocked any more');
    D.paint();
  };
  A.netclose = () => {
    N.sel = null;
    D.paint();
  };
  const cur = () => N.sel && N.by.get(N.sel);
  A.netreplay = () => cur() && replay(cur());
  A.forgefrom = () => cur() && toForge(cur());
  A.pinnet = () => cur() && pin(cur());
  A.netcopy = (b, e) => {
    const r = b.getBoundingClientRect();
    if (cur()) copyMenu(cur(), r.left - 120, r.bottom + 4);
  };
})();
