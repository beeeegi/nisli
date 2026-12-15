(() => {
  'use strict';
  const { st, h, lu, $, $$, views: V, acts: A, kb, sev, store } = D;
  const siteKey = () => (D.hostOf(st.target ? st.target.url : '') || 'page').replace(/^www\./, '');
  const COLORS = [200, 28, 300, 140, 0, 260, 90, 180];

  const J = { results: [], path: '', asking: false };
  const jars = () => store.get('jars:' + siteKey(), []);
  const saveJars = l => store.set('jars:' + siteKey(), l);
  const activeJar = () => store.get('jar-on:' + siteKey(), null);
  async function snapshot() {
    const ck = D.cookies ? await D.cookies() : [];
    const local = D.storageItems ? await D.storageItems('local') : [];
    const session = D.storageItems ? await D.storageItems('session') : [];
    return { cookies: ck, local, session };
  }
  async function wipe(t) {
    const ck = D.cookies ? await D.cookies() : [];
    for (const c of ck) if (st.target === t) await CDP.try('Network.deleteCookies', { name: c.name, domain: c.domain, path: c.path });
    if (st.target === t) await CDP.try('Runtime.evaluate', { expression: 'try{localStorage.clear();sessionStorage.clear()}catch(e){}' });
  }
  async function useJar(name) {
    const t = st.target;
    const j = jars().find(x => x.name === name);
    await wipe(t);
    if (j && st.target === t) {
      const params = j.cookies.map(c => ({ name: c.name, value: c.value, domain: c.domain, path: c.path, secure: c.secure, httpOnly: c.httpOnly, sameSite: c.sameSite, expires: c.session || c.expires <= 0 ? undefined : c.expires }));
      if (params.length) await CDP.try('Network.setCookies', { cookies: params });
      const js = `(()=>{try{${(j.local || []).map(([k, v]) => `localStorage.setItem(${JSON.stringify(k)},${JSON.stringify(v)});`).join('')}${(j.session || []).map(([k, v]) => `sessionStorage.setItem(${JSON.stringify(k)},${JSON.stringify(v)});`).join('')}}catch(e){}})()`;
      if (st.target === t) await CDP.try('Runtime.evaluate', { expression: js });
    }
    if (st.target !== t) return;
    store.set('jar-on:' + siteKey(), name);
    await CDP.try('Page.reload', {});
    D.toast(name ? `Now browsing as ${name}` : 'Signed out (guest)');
    D.testing('Jar', !!name);
    D.paint();
  }
  V.jars = box => {
    const list = jars();
    const on = activeJar();
    const res = J.results;
    box.innerHTML = `<div class="dv-tools"><span style="padding:0 6px;color:hsl(var(--hue) 18% 66%);font-size:12px">Saved logins for ${h(siteKey())}. Each jar holds its cookies and storage.</span></div><div class="jar-grid">${list.map((j, i) => `<button class="jar${on === j.name ? ' on' : ''}" type="button" data-jar="${h(j.name)}" style="--jh:${COLORS[i % COLORS.length]}"><span class="dot">${h(j.name[0].toUpperCase())}</span><b>${h(j.name)}</b><small>${h(j.cookies.length)} cookies · ${new Date(j.at).toLocaleDateString()}</small></button>`).join('')}<button class="jar${on === '' ? ' on' : ''}" type="button" data-jar="" style="--jh:220"><span class="dot">?</span><b>Guest</b><small>no cookies, no storage</small></button>${J.asking ? `<div class="jar" style="--jh:40;display:grid;gap:6px"><input class="dv-in" data-keep="jarname" placeholder="Name, e.g. Alice (admin)" spellcheck="false" style="height:26px;padding:0 8px;border-radius:6px;background:var(--dv-sink)"><small>Enter to save the current login</small></div>` : `<button class="jar" type="button" data-dv="jarsave" style="--jh:40"><span class="dot">${lu('plus')}</span><b>Save this login</b><small>keep the cookies you have now</small></button>`}</div>
    <div class="dv-detail" style="max-height:none;flex:1"><div class="dv-tabs"><button class="dv-tab on">Access check</button><span style="flex:1"></span>${on ? `<button class="dv-b" type="button" data-dv="jarupdate" title="Save the current cookies into ${h(on)}">${lu('refresh-cw')}Update ${h(on)}</button><button class="dv-b" type="button" data-dv="jardel" title="Delete ${h(on)}">${lu('trash')}</button>` : ''}</div><div class="dv-scroll"><div class="dv-kv"><div style="grid-template-columns:1fr"><span style="font-family:inherit;font-size:12px;color:var(--dv-dim)">Request one URL as every saved jar at once. If a normal user gets the same answer as an admin, or one user can read another user’s record, you found broken access control.</span></div></div><div class="px-custom"><input class="dv-in" data-keep="jarpath" placeholder="${h(st.target ? st.target.url : 'https://')}" value="${h(J.path)}" spellcheck="false"><button class="dv-b solid" type="button" data-dv="jartry"${list.length ? '' : ' disabled'}>${lu('users')}Try as every jar</button></div>${res.length ? `<table class="dv-table"><colgroup><col style="width:28%"><col style="width:12%"><col style="width:14%"><col></colgroup><thead><tr><th>Jar</th><th>Status</th><th>Size</th><th>Start of the answer</th></tr></thead><tbody>${res.map(r => `<tr class="${r.status >= 400 ? '' : r.same ? 'bad' : ''}"><td>${h(r.name)}</td><td class="st">${r.error ? 'error' : r.status || '…'}</td><td>${r.body != null ? kb(r.body.length) : ''}</td><td title="${h(r.error || r.body || '')}">${h((r.error || r.body || '').slice(0, 140))}</td></tr>`).join('')}</tbody></table>` : ''}</div></div>`;
  };
  D.after.jars = box => {
    box.addEventListener('click', e => {
      const j = e.target.closest('[data-jar]');
      if (j) useJar(j.dataset.jar);
    });
    const n = $('[data-keep="jarname"]', box);
    if (n) {
      n.focus();
      n.addEventListener('keydown', async e => {
        e.stopPropagation();
        if (e.key === 'Escape') {
          J.asking = false;
          return D.paint();
        }
        if (e.key !== 'Enter' || !n.value.trim()) return;
        const snap = await snapshot();
        const list = jars().filter(x => x.name !== n.value.trim());
        list.push({ name: n.value.trim(), at: Date.now(), ...snap });
        saveJars(list);
        store.set('jar-on:' + siteKey(), n.value.trim());
        J.asking = false;
        D.toast(`Saved ${snap.cookies.length} cookies as ${n.value.trim()}`);
        D.paint();
      });
    }
    const p = $('[data-keep="jarpath"]', box);
    p.addEventListener('input', () => (J.path = p.value));
    p.addEventListener('keydown', e => {
      e.stopPropagation();
      if (e.key === 'Enter') A.jartry();
    });
  };
  A.jarsave = () => {
    J.asking = true;
    D.paint();
  };
  A.jarupdate = async () => {
    const on = activeJar();
    const snap = await snapshot();
    saveJars(jars().map(x => (x.name === on ? { ...x, ...snap, at: Date.now() } : x)));
    D.toast(`${on} updated`);
    D.paint();
  };
  A.jardel = () => {
    const on = activeJar();
    saveJars(jars().filter(x => x.name !== on));
    store.set('jar-on:' + siteKey(), null);
    D.paint();
  };
  A.jartry = () => {
    const url = (J.path || st.target.url).trim();
    if (!/^https?:\/\//.test(url) || !URL.canParse(url)) return D.toast('Use a full http(s) URL');
    const u = new URL(url);
    const sends = c => {
      const d = c.domain.replace(/^\./, '');
      const p = c.path || '/';
      return (u.hostname === d || (c.domain.startsWith('.') && u.hostname.endsWith('.' + d))) && (!c.secure || u.protocol === 'https:' || /^(localhost|127(\.\d+){3}|\[::1\])$|\.localhost$/.test(u.hostname)) && (u.pathname === p || u.pathname.startsWith(p.endsWith('/') ? p : p + '/')) && (c.session || !(c.expires > 0) || c.expires * 1000 > Date.now());
    };
    const list = [...jars(), { name: 'Guest', cookies: [] }];
    J.results = list.map(j => ({ name: j.name, key: 'jar:' + j.name + ':' + Date.now() }));
    list.forEach((j, i) => {
      const cookie = j.cookies.filter(sends).map(c => `${c.name}=${c.value}`).join('; ');
      CDP.shell('send', { key: J.results[i].key, method: 'GET', url, headers: cookie ? { cookie } : {}, body: '' });
    });
    D.paint();
  };
  const prevSent = D.sent;
  D.sent = m => {
    if (m.key && m.key.startsWith('jar:')) {
      const r = J.results.find(x => x.key === m.key);
      if (r) Object.assign(r, m.error ? { error: m.error } : { status: m.status, body: m.body || '' });
      const ok = J.results.filter(x => x.body != null && x.status < 400);
      J.results.forEach(x => (x.same = x.name === 'Guest' && x.status < 400 && ok.length > 1 && ok.some(y => y !== x && y.body === x.body)));
      return D.soon('jars');
    }
    if (prevSent) prevSent(m);
  };

  const PROX = [
    { id: '', name: 'Direct', host: '', ic: 'globe', note: 'your normal connection' },
    { id: 'http://127.0.0.1:8080', name: 'Burp Suite', host: '127.0.0.1:8080', ic: 'crosshair' },
    { id: 'http://127.0.0.1:8081', name: 'OWASP ZAP', host: '127.0.0.1:8081', ic: 'bug' },
    { id: 'http://127.0.0.1:8888', name: 'mitmproxy / Fiddler', host: '127.0.0.1:8888', ic: 'activity' },
    { id: 'socks5://127.0.0.1:9050', name: 'Tor', host: 'socks5 127.0.0.1:9050', ic: 'globe-lock' },
  ];
  const P = { custom: store.get('proxy-custom', ''), busy: false };
  V.proxy = box => {
    const cur = (st.target && st.target.proxy) || '';
    box.innerHTML = `<div class="dv-tools"><span style="padding:0 6px;color:hsl(var(--hue) 18% 70%);font-size:12px">Route only this tab through:</span>${P.busy ? '<span class="tk-c" style="font-size:12px">switching…</span>' : ''}</div><div class="px-list">${PROX.map(p => `<button class="px${cur === p.id ? ' on' : ''}" type="button" data-px="${h(p.id)}"${P.busy ? ' disabled' : ''}><span>${lu(p.ic)}</span><span><b>${h(p.name)}</b><small>${h(p.host || p.note)}</small></span><span class="st${cur === p.id && p.id ? ' ok' : ''}">${cur === p.id ? (p.id ? 'routing' : 'on') : ''}</span></button>`).join('')}${cur && !PROX.some(p => p.id === cur) ? `<button class="px on" type="button"><span>${lu('globe-lock')}</span><span><b>Custom</b><small>${h(cur)}</small></span><span class="st ok">routing</span></button>` : ''}</div><div class="px-custom"><input class="dv-in" data-keep="pxcustom" placeholder="Custom: http://host:port or socks5://host:port" value="${h(P.custom)}" spellcheck="false"><button class="dv-b" type="button" data-dv="pxcustom">Use</button></div><div class="dv-kv"><h4>How it works</h4><div style="grid-template-columns:1fr"><span style="font-family:inherit;font-size:12px;color:var(--dv-dim);line-height:1.6">The tab reopens in its own private session that goes through the proxy. Every other tab keeps your normal connection and logins, so you may need to sign in again inside the proxied tab. For HTTPS through Burp or ZAP, install their CA certificate in Windows first.</span></div></div>`;
  };
  D.after.proxy = box => {
    box.addEventListener('click', e => {
      const p = e.target.closest('[data-px]');
      if (p && !P.busy) route(p.dataset.px);
    });
    const c = $('[data-keep="pxcustom"]', box);
    c.addEventListener('input', () => {
      P.custom = c.value;
      store.set('proxy-custom', P.custom);
    });
    c.addEventListener('keydown', e => {
      e.stopPropagation();
      if (e.key === 'Enter') A.pxcustom();
    });
  };
  function route(server) {
    P.busy = true;
    CDP.shell('proxy', { server });
    D.paint();
    setTimeout(() => {
      if (P.busy) {
        P.busy = false;
        D.paint();
      }
    }, 8000);
  }
  A.pxcustom = () => {
    const v = P.custom.trim();
    if (!/^(https?|socks[45]?):\/\/[^\s/]+:\d+$/i.test(v)) return D.toast('Use http://host:port or socks5://host:port');
    route(v);
  };
  D.proxied = m => {
    P.busy = false;
    if (st.target) st.target.proxy = m.server || '';
    D.testing('Proxy', !!m.server);
    D.toast(m.error ? m.error : m.server ? `This tab now goes through ${m.server}` : 'Proxy off for this tab');
    D.paint();
  };

  const DEC = { input: '', steps: [], auto: false };
  D.decodeText = t => {
    DEC.input = t;
    DEC.steps = [];
    DEC.auto = true;
  };
  function detect(s) {
    s = s.trim();
    if (/^eyJ[\w-]+\.[\w-]*\.[\w-]*$/.test(s)) return 'jwt';
    if (/%[0-9A-Fa-f]{2}/.test(s)) return 'url';
    if (/&(#\d+|#x[0-9a-f]+|[a-z]+);/i.test(s)) return 'html';
    if (/\\u[0-9a-fA-F]{4}|\\x[0-9a-fA-F]{2}/.test(s)) return 'unicode';
    if (/^(0x)?[0-9a-fA-F\s]+$/.test(s) && s.replace(/\s|0x/g, '').length % 2 === 0 && s.length >= 4) return 'hex';
    if (/^\d{10}(\d{3})?$/.test(s)) return 'time';
    if (/^H4sI/.test(s)) return 'gzip';
    if (/^[A-Za-z0-9+/_-]+={0,2}$/.test(s) && s.length >= 4) return 'base64';
    return 'base64';
  }
  const fromB64 = s => {
    const t = s.replace(/-/g, '+').replace(/_/g, '/').replace(/\s/g, '');
    const bin = atob(t + '==='.slice((t.length + 3) % 4));
    try {
      return decodeURIComponent(escape(bin));
    } catch {
      return bin;
    }
  };
  async function op(name, s) {
    switch (name) {
      case 'base64':
        return fromB64(s.trim());
      case 'enc64':
        return btoa(unescape(encodeURIComponent(s)));
      case 'url':
        return decodeURIComponent(s.replace(/\+/g, ' '));
      case 'encurl':
        return encodeURIComponent(s);
      case 'hex': {
        const bin = s.replace(/\s|0x/g, '').match(/.{1,2}/g).map(b => String.fromCharCode(parseInt(b, 16))).join('');
        try {
          return decodeURIComponent(escape(bin));
        } catch {
          return bin;
        }
      }
      case 'enchex':
        return [...new TextEncoder().encode(s)].map(b => b.toString(16).padStart(2, '0')).join('');
      case 'html': {
        const t = document.createElement('textarea');
        t.innerHTML = s;
        return t.value;
      }
      case 'enchtml':
        return s.replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
      case 'unicode':
        return s.replace(/\\u([0-9a-fA-F]{4})/g, (m, x) => String.fromCharCode(parseInt(x, 16))).replace(/\\x([0-9a-fA-F]{2})/g, (m, x) => String.fromCharCode(parseInt(x, 16)));
      case 'jwt': {
        const [a, b, c] = s.trim().split('.');
        const j = x => JSON.stringify(JSON.parse(fromB64(x)), null, 2);
        const body = JSON.parse(fromB64(b));
        const t = k => (body[k] ? `  ${k}: ${new Date(body[k] * 1000).toISOString()}${k === 'exp' && body[k] * 1000 < Date.now() ? '  (expired)' : ''}\n` : '');
        return `header\n${j(a)}\n\npayload\n${j(b)}\n${t('iat') || t('nbf') || t('exp') ? '\ntimes\n' + t('iat') + t('nbf') + t('exp') : ''}\nsignature\n${c || '(none)'} (not verified)${/"alg"\s*:\s*"none"/i.test(fromB64(a)) ? '\n\n⚠ alg is "none": the token is unsigned' : ''}`;
      }
      case 'time': {
        const n = Number(s.trim());
        const d = new Date(s.trim().length > 11 ? n : n * 1000);
        return `${d.toISOString()}\n${d.toString()}`;
      }
      case 'gzip': {
        const bytes = Uint8Array.from(atob(s.trim()), c => c.charCodeAt(0));
        const out = await new Response(new Blob([bytes]).stream().pipeThrough(new DecompressionStream('gzip'))).text();
        return out;
      }
      case 'sha1':
      case 'sha256':
      case 'sha512': {
        const b = await crypto.subtle.digest(name === 'sha1' ? 'SHA-1' : name === 'sha256' ? 'SHA-256' : 'SHA-512', new TextEncoder().encode(s));
        return [...new Uint8Array(b)].map(x => x.toString(16).padStart(2, '0')).join('');
      }
      case 'json':
        return JSON.stringify(JSON.parse(s), null, 2);
    }
    throw new Error('unknown');
  }
  const OPS = [['base64', 'Base64'], ['url', 'URL'], ['hex', 'Hex'], ['html', 'HTML entities'], ['unicode', '\\u escapes'], ['jwt', 'JWT'], ['gzip', 'Gzip (base64)'], ['time', 'Timestamp'], ['json', 'Pretty JSON'], ['enc64', 'To Base64'], ['encurl', 'To URL'], ['enchex', 'To hex'], ['enchtml', 'To entities'], ['sha1', 'SHA-1'], ['sha256', 'SHA-256'], ['sha512', 'SHA-512']];
  V.decoder = box => {
    const guess = DEC.input.trim() ? detect(DEC.input) : '';
    box.innerHTML = `<textarea class="dec-in" data-keep="decin" placeholder="Paste or select any token, hash or string" spellcheck="false">${h(DEC.input)}</textarea><div class="dec-guess">${guess ? `${lu('sparkle')} Looks like <b style="color:var(--accent);margin:0 4px">${h((OPS.find(o => o[0] === guess) || [, guess])[1])}</b>` : 'Tip: select text anywhere in DevTools and choose Decode.'}</div><div class="dec-ops">${OPS.map(([k, l]) => `<button class="dv-chip${k === guess ? ' on' : ''}" data-dec="${k}">${h(l)}</button>`).join('')}</div><div class="dv-scroll" data-steps>${DEC.steps.map((s, i) => `<div class="dec-step${s.ok ? '' : ' bad'} stay"><header>${lu(s.ok ? 'circle-check' : 'circle-alert')}<b>${h(s.label)}</b><button class="dv-b" type="button" data-decuse="${i}" title="Use as the new input">${lu('arrow-up')}</button><button class="dv-b" type="button" data-deccp="${i}" title="Copy">${lu('copy')}</button></header><pre>${h(s.v)}</pre></div>`).join('')}</div>`;
  };
  async function run(name) {
    let out;
    try {
      const v = await op(name, DEC.input);
      out = { ok: true, v };
    } catch {
      out = { ok: false, v: `Could not read it as ${(OPS.find(o => o[0] === name) || [, name])[1]}` };
    }
    DEC.steps.unshift({ ...out, label: (OPS.find(o => o[0] === name) || [, name])[1] });
    DEC.steps = DEC.steps.slice(0, 12);
    D.paint();
  }
  D.after.decoder = box => {
    const inp = $('[data-keep="decin"]', box);
    inp.addEventListener('input', () => {
      DEC.input = inp.value;
      clearTimeout(DEC._t);
      DEC._t = setTimeout(() => {
        const g = $('.dec-guess', box);
        const guess = DEC.input.trim() ? detect(DEC.input) : '';
        if (g) g.innerHTML = guess ? `${lu('sparkle')} Looks like <b style="color:var(--accent);margin:0 4px">${h((OPS.find(o => o[0] === guess) || [, guess])[1])}</b>` : '';
      }, 150);
    });
    box.addEventListener('click', e => {
      const b = e.target.closest('[data-dec]');
      if (b) return run(b.dataset.dec);
      const u = e.target.closest('[data-decuse]');
      if (u) {
        DEC.input = DEC.steps[Number(u.dataset.decuse)].v;
        return D.paint();
      }
      const c = e.target.closest('[data-deccp]');
      if (c) D.copy(DEC.steps[Number(c.dataset.deccp)].v, 'Result');
    });
    if (DEC.auto && DEC.input.trim()) {
      DEC.auto = false;
      run(detect(DEC.input));
    }
  };

  V.notes = box => {
    const notes = st.notes;
    box.innerHTML = `<div class="dv-tools"><span style="padding:0 6px;color:hsl(var(--hue) 18% 66%);font-size:12px">${notes.length} pinned finding${notes.length === 1 ? '' : 's'}</span><span style="flex:1"></span>${notes.length ? `<button class="dv-b" type="button" data-dv="notemd" title="Copy as a Markdown report">${lu('copy')}Copy report</button><button class="dv-b" type="button" data-dv="notesave" title="Save the report to Downloads">${lu('file-down')}Save</button><button class="dv-b" type="button" data-dv="noteclear" title="Delete all">${lu('trash')}</button>` : ''}</div>${notes.length ? `<div class="dv-scroll"><div class="dv-cards">${notes.map(n => `<div class="note-item" data-note="${h(n.id)}">${sev(n.sev || 'i')}<div><b>${h(n.title)}</b><div style="color:hsl(var(--hue) 16% 56%);font-size:11px;margin-top:2px">${n.cat ? h(n.cat) + ' · ' : ''}${h(n.host)} · ${new Date(n.at).toLocaleString()}</div>${n.detail ? `<div style="color:hsl(var(--hue) 18% 74%);font-family:var(--mono);font-size:11px;margin-top:4px;overflow-wrap:anywhere;white-space:pre-wrap">${h(n.detail)}</div>` : ''}${n.curl ? `<details style="margin-top:4px"><summary style="cursor:pointer;font-size:11px;color:var(--dv-dim)">Request as cURL</summary><pre class="dv-raw" style="padding:6px 0">${h(n.curl)}</pre></details>` : ''}<textarea data-noteedit="${h(n.id)}" placeholder="Add your own note…" spellcheck="false">${h(n.note || '')}</textarea></div><button class="dv-b" type="button" data-notedel="${h(n.id)}" title="Delete">${lu('trash')}</button></div>`).join('')}</div></div>` : `<div class="empty">${lu('notebook-pen')}<div>Pin findings here from any panel.<br>Notes stay after you close DevTools.</div></div>`}`;
  };
  D.after.notes = box => {
    box.addEventListener('click', e => {
      const d = e.target.closest('[data-notedel]');
      if (d) {
        st.notes = st.notes.filter(n => String(n.id) !== d.dataset.notedel);
        D.saveNotes();
        D.paint();
      }
    });
    box.addEventListener('input', e => {
      const t = e.target.closest('[data-noteedit]');
      if (!t) return;
      const n = st.notes.find(x => String(x.id) === t.dataset.noteedit);
      if (n) {
        n.note = t.value;
        clearTimeout(st._ns);
        st._ns = setTimeout(D.saveNotes, 300);
      }
    });
  };
  function report() {
    const by = {};
    st.notes.forEach(n => (by[n.host] = by[n.host] || []).push(n));
    return `# Findings\n\n` + Object.entries(by).map(([host, ns]) => `## ${host}\n\n` + ns.map(n => `- **[${({ h: 'HIGH', m: 'MEDIUM', l: 'LOW' }[n.sev] || 'INFO')}] ${n.title}**${n.cat ? ` _(${n.cat})_` : ''}\n` + (n.detail ? `  - ${n.detail.replace(/\n/g, '\n    ')}\n` : '') + (n.note ? `  - Note: ${n.note}\n` : '') + (n.curl ? `\n  \`\`\`sh\n  ${n.curl.replace(/\n/g, '\n  ')}\n  \`\`\`\n` : '')).join('')).join('\n');
  }
  A.notemd = () => D.copy(report(), 'Markdown report');
  A.notesave = () => {
    CDP.shell('save', { name: `findings-${new Date().toISOString().slice(0, 10)}.md`, text: report() });
  };
  A.noteclear = () => {
    if (!st._nc || Date.now() - st._nc > 4000) {
      st._nc = Date.now();
      return D.toast('Press again to delete every note');
    }
    st.notes = [];
    D.saveNotes();
    D.paint();
  };
  const prevBadge = D.badge;
  D.badge = id => (id === 'notes' ? st.notes.length : prevBadge ? prevBadge(id) : 0);
})();
