(() => {
  'use strict';
  const wait = new Map();
  const subs = new Map();
  const queue = [];
  let seq = 1000000;
  let ws = null;
  const q = new URLSearchParams(location.search);
  const wsUrl = q.get('ws');

  function out(msg) {
    const s = JSON.stringify(msg);
    if (!ws) return console.log('nisli-cdp:' + (window.D && D.st.target ? D.st.target.id : -1) + ':' + s);
    if (ws.readyState === 1) ws.send(s);
    else queue.push(s);
  }

  function recv(m) {
    if (typeof m === 'string') m = JSON.parse(m);
    if (m.id != null) {
      const w = wait.get(m.id);
      if (!w) return;
      wait.delete(m.id);
      if (m.error) w.no(Object.assign(new Error(m.error.message || 'failed'), { code: m.error.code, method: w.method }));
      else w.ok(m.result || {});
      return;
    }
    for (const key of [m.method, '*']) {
      const list = subs.get(key);
      if (!list) continue;
      for (const fn of list.slice()) {
        try {
          fn(m.params || {}, m.method);
        } catch (e) {
          console.error(e);
        }
      }
    }
  }

  const CDP = {
    test: !!wsUrl,
    send(method, params = {}) {
      const id = ++seq;
      return new Promise((ok, no) => {
        wait.set(id, { ok, no, method });
        out({ id, method, params });
      });
    },
    try(method, params) {
      return CDP.send(method, params).catch(() => null);
    },
    on(method, fn) {
      if (!subs.has(method)) subs.set(method, []);
      subs.get(method).push(fn);
      return () => subs.set(method, subs.get(method).filter(f => f !== fn));
    },
    shell(op, data = {}) {
      const msg = JSON.stringify({ op, ...data });
      if (!ws) return console.log('nisli-dev:' + msg);
      if (op === 'copy' && navigator.clipboard) navigator.clipboard.writeText(data.text).catch(() => {});
      if (op === 'send') {
        fetch(data.url, { method: data.method, headers: data.headers, body: data.body || undefined })
          .then(async r => CDP.onHost && CDP.onHost({ type: 'sent', key: data.key, status: r.status, headers: [...r.headers], body: await r.text(), ms: 0 }))
          .catch(e => CDP.onHost && CDP.onHost({ type: 'sent', key: data.key, error: String(e) }));
      }
    },
    drop() {
      for (const w of wait.values()) w.no(new Error('detached'));
      wait.clear();
    },
    onHost: null,
  };

  window.__nisli = {
    recv,
    host(m) {
      if (CDP.onHost) CDP.onHost(m);
    },
  };
  window.CDP = CDP;

  if (wsUrl) {
    ws = new WebSocket(wsUrl);
    ws.onopen = () => {
      queue.splice(0).forEach(s => ws.send(s));
      setTimeout(() => CDP.onHost && CDP.onHost({ type: 'target', id: 1, url: q.get('url') || '', title: q.get('title') || '', live: true, dock: q.get('dock') || 'right' }), 0);
    };
    ws.onmessage = e => recv(e.data);
  }
})();
