(() => {
  'use strict';
  const { st, h, lu, $, $$, views: V, acts: A, kb, sev, store } = D;
  const pin = b => btoa(unescape(encodeURIComponent(JSON.stringify(b))));
  const unpin = s => JSON.parse(decodeURIComponent(escape(atob(s))));
  const lineAt = (text, i) => {
    let n = 0;
    for (let j = text.indexOf('\n'); j >= 0 && j < i; j = text.indexOf('\n', j + 1)) n++;
    return n;
  };

  const X = { url: null, list: null, running: false, cat: 'all', score: 0, grade: '' };
  const CATS = ['CSP', 'Headers', 'TLS', 'Cookies', 'CORS', 'Mixed', 'Markup'];
  D.resets.push(() => Object.assign(X, { url: null, list: null, running: false }));
  CDP.on('Page.frameNavigated', p => !p.frame.parentId && Object.assign(X, { url: null, list: null }));
  const MARKUP = `(()=>{const o={};const https=location.protocol==='https:';o.http=!https;o.formsHttp=[...document.forms].filter(f=>f.action&&f.action.startsWith('http:')).map(f=>f.action).slice(0,5);o.pwOnHttp=!https&&!!document.querySelector('input[type=password]');o.pwNoAuto=document.querySelectorAll('input[type=password][autocomplete=off]').length;o.inline=document.querySelectorAll('[onclick],[onload],[onerror],[onmouseover],[onsubmit],[onchange],[oninput],[onfocus]').length;o.jsLinks=document.querySelectorAll('a[href^="javascript:" i]').length;o.blank=[...document.querySelectorAll('a[target=_blank]')].filter(a=>!/noopener|noreferrer/.test(a.rel)).length;o.noSri=[...document.scripts].filter(s=>s.src&&new URL(s.src,location.href).host!==location.host&&!s.integrity).map(s=>s.src).slice(0,8);o.iframes=[...document.querySelectorAll('iframe')].filter(f=>!f.hasAttribute('sandbox')).map(f=>f.src||'(inline)').slice(0,5);o.metaCsp=[...document.querySelectorAll('meta[http-equiv="Content-Security-Policy" i]')].map(m=>m.content);return o})()`;
  async function scan() {
    if (X.running) return;
    const doc = D.mainDoc && D.mainDoc();
    X.running = true;
    D.soon('xray');
    try {
      const list = [];
      const add = (cat, s, title, detail, why) => list.push({ cat, sev: s, title, detail, why });
      const r = await CDP.try('Runtime.evaluate', { expression: MARKUP, returnByValue: true });
      const mk = r && r.result ? r.result.value || {} : {};
      const url = st.target.url;
      const https = /^https:/.test(url);
      const hd = doc ? doc.rawRs || doc.rs || {} : null;
      if (!https && /^http:/.test(url)) add('TLS', 'h', 'This page is not using HTTPS', url, 'Anyone on the same network can read and change everything on it, including passwords.');
      if (!hd) add('Headers', 'i', 'Reload the page to check its headers', 'Headers are read from the page load, which happened before DevTools opened.', 'X-ray needs the original response of the page.');
      if (hd) {
        const csp = hd['content-security-policy'] || (mk.metaCsp && mk.metaCsp[0]) || '';
        if (!csp) add('CSP', 'm', 'No Content-Security-Policy', 'The page sets no CSP header', 'Without a CSP, any HTML injection can load and run any script.');
        else {
          const dir = n => (csp.match(new RegExp(`(?:^|;)\\s*${n}\\s+([^;]*)`, 'i')) || [])[1];
          const scr = dir('script-src') || dir('default-src') || '';
          const strict = /'nonce-|'sha(256|384|512)-|'strict-dynamic'/.test(scr);
          if (/'unsafe-inline'/.test(scr) && !strict) add('CSP', 'h', "CSP allows 'unsafe-inline' scripts", `script-src ${scr}`, 'Injected inline scripts will run, so one HTML injection becomes script execution.');
          if (/'unsafe-eval'/.test(scr)) add('CSP', 'm', "CSP allows 'unsafe-eval'", `script-src ${scr}`, 'eval() and new Function() stay available to attackers.');
          if (/(^|\s)(\*|https?:|data:)(\s|$)/.test(scr)) add('CSP', 'm', 'CSP allows scripts from almost anywhere', `script-src ${scr}`, 'A wildcard or bare scheme lets attackers host their own script somewhere allowed.');
          if (!dir('object-src') && !/default-src\s+'none'/.test(csp)) add('CSP', 'l', 'CSP has no object-src', csp.slice(0, 160), "Plugins can still load; set object-src 'none'.");
          if (!dir('base-uri')) add('CSP', 'l', 'CSP has no base-uri', '', 'An injected <base> tag can redirect relative script URLs.');
        }
        const hsts = hd['strict-transport-security'];
        if (https && !hsts) add('Headers', 'm', 'No Strict-Transport-Security', 'HSTS header missing', 'Browsers may be tricked into plain HTTP on the first visit.');
        else if (hsts && Number((hsts.match(/max-age=(\d+)/) || [])[1] || 0) < 15552000) add('Headers', 'l', 'HSTS max-age is short', hsts, 'Less than 180 days gives a smaller protection window.');
        if (!hd['x-frame-options'] && !/frame-ancestors/i.test(csp)) add('Headers', 'm', 'Page can be framed by any site', 'No X-Frame-Options or frame-ancestors', 'Clickjacking: another site can overlay this page and steer clicks.');
        if ((hd['x-content-type-options'] || '').toLowerCase() !== 'nosniff') add('Headers', 'l', 'No X-Content-Type-Options: nosniff', '', 'Browsers may guess content types and run files as scripts.');
        if (!hd['referrer-policy']) add('Headers', 'l', 'No Referrer-Policy', '', 'Full URLs (with tokens in them) can leak to other sites.');
        const banner = ['server', 'x-powered-by', 'x-aspnet-version', 'x-aspnetmvc-version', 'x-generator'].filter(k => hd[k] && /\d/.test(hd[k])).map(k => `${k}: ${hd[k]}`);
        if (banner.length) add('Headers', 'l', 'Server software and version disclosed', banner.join(' · '), 'Exact versions help attackers match known vulnerabilities.');
        if (hd['access-control-allow-origin'] === '*' && /true/i.test(hd['access-control-allow-credentials'] || '')) add('CORS', 'h', 'CORS allows any origin with credentials', 'Access-Control-Allow-Origin: * and Allow-Credentials: true', 'Any site may read responses with the user’s cookies.');
      }
      for (const e of D.reqs ? D.reqs() : []) {
        const o = (e.rq && (e.rq.origin || '')) || '';
        const ac = (e.rawRs || e.rs || {})['access-control-allow-origin'];
        if (ac && o && ac === o && D.hostOf(o) !== D.hostOf(e.url) && /true/i.test((e.rawRs || e.rs || {})['access-control-allow-credentials'] || '')) {
          add('CORS', 'm', 'API reflects the Origin with credentials', `${e.host}: Access-Control-Allow-Origin: ${ac}`, 'If any origin is reflected, every site can read this API as the logged-in user.');
          break;
        }
      }
      if (https) {
        const mixed = (D.reqs ? D.reqs() : []).filter(e => /^http:/.test(e.url));
        const active = mixed.filter(e => /js|css|xhr|doc/.test(e.kind));
        if (active.length) add('Mixed', 'h', 'Scripts or data loaded over plain HTTP', active.slice(0, 3).map(e => e.url).join('\n'), 'They can be read or swapped by anyone on the network.');
        else if (mixed.length) add('Mixed', 'm', 'Images or media loaded over plain HTTP', mixed.slice(0, 3).map(e => e.url).join('\n'), 'They leak what the user views and can be swapped.');
      }
      const sec = doc && doc.sec;
      if (sec) {
        const days = Math.round((sec.validTo * 1000 - Date.now()) / 86400000);
        if (/TLS 1\.[01]\b/.test(sec.protocol)) add('TLS', 'h', `Old ${sec.protocol}`, sec.cipher, 'TLS 1.0 and 1.1 are broken and deprecated.');
        else add('TLS', days < 14 ? 'm' : 'l', `${sec.protocol}, certificate valid ${days} more days`, `${sec.cipher} · ${sec.issuer}`, days < 14 ? 'The certificate expires very soon.' : 'Healthy connection.');
      }
      const ck = D.cookies ? await D.cookies() : [];
      const host = D.hostOf(url).replace(/^www\./, '');
      ck.filter(c => c.domain.replace(/^\./, '').endsWith(host) || host.endsWith(c.domain.replace(/^\./, ''))).forEach(c => {
        const sess = /sess|sid|auth|token|jwt|login|remember|csrf/i.test(c.name);
        if (sess && !c.httpOnly) add('Cookies', 'm', `${c.name} cookie is readable by scripts`, `${c.name} · no HttpOnly`, 'An XSS payload can steal it.');
        if (https && !c.secure) add('Cookies', sess ? 'm' : 'l', `${c.name} cookie can travel over HTTP`, `${c.name} · no Secure`, 'It may be sent unencrypted.');
        if (c.sameSite === 'None' && !c.secure) add('Cookies', 'm', `${c.name} has SameSite=None without Secure`, c.name, 'Browsers reject or downgrade it, and it rides on cross-site requests.');
      });
      if (mk.formsHttp && mk.formsHttp.length) add('Markup', 'h', 'Form submits over plain HTTP', mk.formsHttp.join('\n'), 'Whatever is typed is sent unencrypted.');
      if (mk.pwOnHttp) add('Markup', 'h', 'Password field on an HTTP page', url, 'Passwords typed here travel unencrypted.');
      if (mk.inline) add('Markup', 'l', `${mk.inline} inline event handlers`, 'onclick=, onerror=, …', "They force 'unsafe-inline' in a CSP and make XSS easier.");
      if (mk.jsLinks) add('Markup', 'l', `${mk.jsLinks} javascript: links`, '', 'They need unsafe-inline and are a common XSS sink.');
      if (mk.noSri && mk.noSri.length) add('Markup', 'l', `${mk.noSri.length} third-party scripts without integrity`, mk.noSri.join('\n'), 'If that CDN is compromised, the code runs here unchecked.');
      if (mk.iframes && mk.iframes.length) add('Markup', 'l', `${mk.iframes.length} iframes without sandbox`, mk.iframes.join('\n'), 'Framed content keeps full powers.');
      if (mk.blank) add('Markup', 'i', `${mk.blank} links open new tabs without rel=noopener`, '', 'Modern browsers default to noopener, older ones let the new page reach back.');
      const pts = list.reduce((a, f) => a + (f.sev === 'h' ? 22 : f.sev === 'm' ? 9 : f.sev === 'l' ? 3 : 0), 0);
      X.score = Math.max(5, 100 - pts);
      X.grade = X.score >= 90 ? 'A' : X.score >= 75 ? 'B' : X.score >= 60 ? 'C' : X.score >= 40 ? 'D' : 'F';
      X.list = list.sort((a, b) => 'hmli'.indexOf(a.sev) - 'hmli'.indexOf(b.sev));
      X.url = url;
      X.anim = true;
    } catch (e) {
      Object.assign(X, { list: [{ cat: 'Markup', sev: 'i', title: 'Scan failed', detail: e.message, why: '' }], url: st.target.url, score: 0, grade: '' });
    } finally {
      X.running = false;
    }
    D.soon('xray');
    D.chrome();
  }
  V.xray = box => {
    if (!X.list || X.url !== st.target.url) {
      if (!X.running) setTimeout(scan, 0);
      box.innerHTML = `<div class="dv-off">${lu('scan-line')}<div>Scanning ${h(D.hostOf(st.target.url))}…</div></div>`;
      return;
    }
    const list = X.list;
    const col = X.grade === 'A' || X.grade === 'B' ? 'var(--sev-l)' : X.grade === 'C' ? 'var(--sev-m)' : 'var(--sev-h)';
    const shown = list.filter(f => X.cat === 'all' || f.cat === X.cat);
    const circ = 2 * Math.PI * 42;
    box.innerHTML = `<div class="dv-scroll" data-xray><div class="xr-top"><div class="ring" style="--c:${col}"><svg viewBox="0 0 100 100"><circle class="bg" cx="50" cy="50" r="42"></circle><circle class="fg" cx="50" cy="50" r="42" stroke-dasharray="${circ}" stroke-dashoffset="${X.anim ? circ : circ * (1 - X.score / 100)}" data-ring="${circ * (1 - X.score / 100)}"></circle></svg><b>${X.grade}</b></div><div><h3>${h(D.hostOf(st.target.url))}</h3><p>${list.filter(f => f.sev === 'h').length} high · ${list.filter(f => f.sev === 'm').length} medium · ${list.filter(f => f.sev === 'l').length} low. Score ${X.score}/100.</p></div><span style="flex:1"></span><button class="dv-b" type="button" data-dv="xrayrescan" title="Scan again">${lu('scan-line')}Rescan</button><button class="dv-b" type="button" data-dv="xraycopy" title="Copy as a Markdown report">${lu('copy')}</button></div>
    <div class="xr-cats"><button class="xr-cat${X.cat === 'all' ? ' on' : ''}" data-xc="all"><span>All</span><b>${list.length}</b></button>${CATS.map(c => { const fs = list.filter(f => f.cat === c); const worst = fs[0]; return `<button class="xr-cat${X.cat === c ? ' on' : ''}" data-xc="${c}" style="--c:${worst ? (worst.sev === 'h' ? 'var(--sev-h)' : worst.sev === 'm' ? 'var(--sev-m)' : 'var(--sev-l)') : 'var(--vapor)'}"><span>${c}</span><b>${fs.length}</b></button>`; }).join('')}</div>
    <div class="dv-cards">${shown.map((f, i) => `<section class="dv-card${X.anim ? ' drop' : ''} sev-${f.sev}" style="--i:${i}"><header>${sev(f.sev)}<b>${h(f.title)}</b><button class="dv-b" type="button" data-pinf="${pin({ sev: f.sev, title: f.title, detail: (f.detail ? f.detail + ' — ' : '') + f.why, cat: 'X-ray · ' + f.cat })}" title="Pin to Notes">${lu('pin')}</button></header>${f.detail ? `<p><code style="white-space:pre-wrap">${h(f.detail)}</code></p>` : ''}<p class="why">${h(f.why)}</p></section>`).join('') || '<div class="empty">Nothing found in this category.</div>'}</div></div>`;
  };
  D.after.xray = box => {
    const ring = $('[data-ring]', box);
    if (ring && X.anim) requestAnimationFrame(() => (ring.style.strokeDashoffset = ring.dataset.ring));
    X.anim = false;
    box.addEventListener('click', e => {
      const c = e.target.closest('[data-xc]');
      if (c) {
        X.cat = c.dataset.xc;
        D.paint();
      }
    });
  };
  A.xrayrescan = () => {
    X.list = null;
    scan();
    D.paint();
  };
  A.xraycopy = () => D.copy(`# X-ray: ${D.hostOf(st.target.url)} (${X.grade}, ${X.score}/100)\n\n` + (X.list || []).map(f => `- **[${f.sev.toUpperCase()}] ${f.title}** (${f.cat})\n  ${f.detail ? f.detail.replace(/\n/g, ' ') + '\n  ' : ''}${f.why}`).join('\n'), 'Report');
  A.pinf = b => D.addNote(unpin(b.dataset.pinf));
  D.grade = () => (X.list && X.url === (st.target && st.target.url) ? X.grade : '');

  const PATTERNS = [
    ['AWS access key id', /\b(?:AKIA|ASIA)[0-9A-Z]{16}\b/g, 'h'],
    ['AWS secret key', /aws.{0,24}(?:secret|private).{0,8}['"]([0-9a-zA-Z/+]{40})['"]/gi, 'h'],
    ['Private key', /-----BEGIN (?:RSA |EC |DSA |OPENSSH |PGP )?PRIVATE KEY( BLOCK)?-----/g, 'h'],
    ['Stripe secret key', /\b(?:sk|rk)_live_[0-9a-zA-Z]{20,}\b/g, 'h'],
    ['Stripe publishable key', /\bpk_live_[0-9a-zA-Z]{20,}\b/g, 'l'],
    ['GitHub token', /\bgh[pousr]_[A-Za-z0-9]{36,}\b/g, 'h'],
    ['Slack token', /\bxox[baprs]-[0-9A-Za-z-]{10,}\b/g, 'h'],
    ['Slack webhook', /https:\/\/hooks\.slack\.com\/services\/[A-Za-z0-9/]{20,}/g, 'h'],
    ['SendGrid key', /\bSG\.[\w-]{22}\.[\w-]{43}\b/g, 'h'],
    ['Google API key', /\bAIza[0-9A-Za-z_-]{35}\b/g, 'm'],
    ['Mailgun key', /\bkey-[0-9a-zA-Z]{32}\b/g, 'm'],
    ['Twilio key', /\bSK[0-9a-fA-F]{32}\b/g, 'm'],
    ['JSON Web Token', /\beyJ[A-Za-z0-9_-]{8,}\.eyJ[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{6,}\b/g, 'm'],
    ['Hard-coded secret', /\b(?:api[_-]?key|apikey|secret|client[_-]?secret|access[_-]?token|auth[_-]?token|passw(?:or)?d)\b['"]?\s*[:=]\s*['"]([^'"\s]{12,})['"]/gi, 'm'],
    ['Internal address', /https?:\/\/[a-z0-9.-]+\.(?:internal|local|corp|lan|intranet|localdomain)(?::\d+)?[^\s'"<>)]*/gi, 'm'],
    ['Private IP address', /\b(?:10\.\d{1,3}\.\d{1,3}\.\d{1,3}|192\.168\.\d{1,3}\.\d{1,3}|172\.(?:1[6-9]|2\d|3[01])\.\d{1,3}\.\d{1,3})\b/g, 'l'],
    ['Firebase database', /\b[a-z0-9-]+\.firebaseio\.com\b/g, 'l'],
    ['Source map', /\/\/[#@]\s*sourceMappingURL=(?!data:)(\S+)/g, 'l'],
  ];
  const PLACEHOLDER = /^(?:x+|\*+|your[_-]|example|changeme|placeholder|undefined|null|true|false|test|demo)/i;
  const SEC = { list: null, running: false, done: 0, total: 0 };
  D.resets.push(() => Object.assign(SEC, { list: null, running: false }));
  CDP.on('Page.frameNavigated', p => !p.frame.parentId && Object.assign(SEC, { list: null }));
  async function hunt() {
    if (SEC.running) return;
    SEC.running = true;
    const found = new Map();
    const look = (text, where, url) => {
      if (!text || text.length > 6000000) return;
      for (const [kind, re, s] of PATTERNS) {
        re.lastIndex = 0;
        let m;
        let n = 0;
        while ((m = re.exec(text)) && n++ < 40) {
          const value = m[1] && kind !== 'Source map' ? m[1] : m[0];
          if (kind === 'Hard-coded secret' && PLACEHOLDER.test(value)) continue;
          const key = kind + '|' + value;
          if (found.has(key)) continue;
          found.set(key, { kind, sev: s, value, where, url, line: url ? lineAt(text, m.index) : null });
        }
      }
    };
    try {
      const files = D.allScripts ? D.allScripts() : [];
      const bodies = (D.reqs ? D.reqs() : []).filter(e => e.kind === 'xhr' && e.done && !e.failed && e.size < 2000000).slice(-60);
      SEC.total = files.length + bodies.length + 3;
      SEC.done = 0;
      D.soon('secrets');
      for (const f of files) {
        const t = await D.sourceText(f);
        look(t, (f.url.split('?')[0].split('/').pop() || f.url) , f.url);
        SEC.done++;
        D.soon('secrets');
      }
      for (const e of bodies) {
        const b = await D.bodyOf(e);
        if (b && !b.none) look(b.b64 ? '' : b.text, `response of ${e.path.split('?')[0]}`, null);
        SEC.done++;
      }
      for (const which of ['local', 'session']) {
        const items = D.storageItems ? await D.storageItems(which) : [];
        for (const [k, v] of items || []) look(`${k}="${v}"`, `${which}Storage.${k}`, null);
        SEC.done++;
      }
      const ck = D.cookies ? await D.cookies() : [];
      ck.forEach(c => look(c.value, `cookie ${c.name}`, null));
    } catch (e) {
      console.error(e);
    }
    SEC.list = [...found.values()].sort((a, b) => 'hml'.indexOf(a.sev) - 'hml'.indexOf(b.sev));
    SEC.running = false;
    D.soon('secrets');
    D.chrome();
  }
  V.secrets = box => {
    if (!SEC.list) {
      if (!SEC.running) setTimeout(hunt, 0);
      box.innerHTML = `<div class="dv-off">${lu('key-round')}<div>Reading scripts, responses and storage… ${SEC.total ? `${SEC.done}/${SEC.total}` : ''}</div></div>`;
      return;
    }
    const list = SEC.list;
    box.innerHTML = `<div class="dv-tools"><span style="padding:0 6px;color:hsl(var(--hue) 18% 66%);font-size:12px">${list.length} possible secret${list.length === 1 ? '' : 's'} in scripts, responses, storage and cookies</span><span style="flex:1"></span><button class="dv-b" type="button" data-dv="secrescan">${lu('rotate-cw')}Rescan</button>${list.length ? `<button class="dv-b" type="button" data-dv="pinallsec">${lu('pin')}Pin all</button>` : ''}</div><div class="dv-scroll"><div class="dv-cards">${list.map((s, i) => `<section class="dv-card sev-${s.sev}"><header>${sev(s.sev)}<b>${h(s.kind)}</b><button class="dv-b" type="button" data-secdec="${i}" title="Decode">${lu('binary')}</button>${s.url ? `<button class="dv-b" type="button" data-secsrc="${i}" title="Open where it was found">${lu('file-code')}</button>` : ''}<button class="dv-b" type="button" data-seccopy="${i}" title="Copy">${lu('copy')}</button></header><p><code style="overflow-wrap:anywhere">${h(s.value.length > 200 ? s.value.slice(0, 200) + '…' : s.value)}</code></p><p class="loc">Found in ${h(s.where)}${s.line != null ? ':' + (s.line + 1) : ''}</p></section>`).join('') || `<div class="empty">${lu('circle-check')}<div>No keys, tokens or internal addresses found.</div></div>`}</div></div>`;
  };
  D.after.secrets = box =>
    box.addEventListener('click', e => {
      const list = SEC.list || [];
      const d = e.target.closest('[data-secdec]');
      const s = e.target.closest('[data-secsrc]');
      const c = e.target.closest('[data-seccopy]');
      if (d && D.decodeText) {
        D.decodeText(list[d.dataset.secdec].value);
        D.open('decoder');
      } else if (s) {
        const x = list[s.dataset.secsrc];
        D.openUrl(x.url, x.line);
      } else if (c) D.copy(list[c.dataset.seccopy].value, list[c.dataset.seccopy].kind);
    });
  A.secrescan = () => {
    SEC.list = null;
    D.paint();
  };
  A.pinallsec = () => (SEC.list || []).forEach(s => D.addNote({ sev: s.sev, title: s.kind, detail: `${s.value} — ${s.where}`, cat: 'Secrets' }));

  const EP = { code: null, running: false };
  D.resets.push(() => Object.assign(EP, { code: null, running: false }));
  CDP.on('Page.frameNavigated', p => !p.frame.parentId && Object.assign(EP, { code: null }));
  const norm = p => p.split('?')[0].split('#')[0].replace(/\/\d+(?=\/|$)/g, '/{id}').replace(/\/[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}(?=\/|$)/gi, '/{uuid}').replace(/\/[0-9a-f]{24,}(?=\/|$)/gi, '/{hash}');
  async function mine() {
    if (EP.running) return;
    EP.running = true;
    const out = [];
    const page = D.hostOf(st.target.url).replace(/^www\./, '');
    const rel = /["'`](\/(?:api|v\d+|graphql|gql|rest|auth|oauth|admin|internal|user|users|account|accounts|me|login|logout|session|token|upload|search|private|debug)\b[^"'`\s<>\\]{0,120})["'`]/g;
    const abs = /["'`](https?:\/\/[a-z0-9.-]+(?::\d+)?\/[^"'`\s<>\\]{0,160})["'`]/gi;
    for (const f of D.allScripts ? D.allScripts() : []) {
      const t = await D.sourceText(f);
      if (!t || t.length > 6000000) continue;
      const file = f.url.split('?')[0].split('/').pop() || f.url;
      for (const re of [rel, abs]) {
        re.lastIndex = 0;
        let m;
        while ((m = re.exec(t))) {
          const v = m[1];
          if (/\.(png|jpe?g|gif|svg|webp|css|woff2?|ttf|ico|mp4|map)(\?|$)/i.test(v)) continue;
          if (re === abs && !(D.hostOf(v).endsWith(page) || /api|graphql|internal|admin/i.test(v))) continue;
          const before = t.slice(Math.max(0, m.index - 60), m.index).toUpperCase();
          const meth = (before.match(/\b(POST|PUT|PATCH|DELETE)\b/g) || []).pop() || '';
          out.push({ path: re === abs ? v : v, host: re === abs ? D.hostOf(v) : '', m: meth, src: file, url: f.url, line: lineAt(t, m.index) });
        }
      }
    }
    EP.code = out;
    EP.running = false;
    D.soon('endpoints');
  }
  V.endpoints = box => {
    if (!EP.code && !EP.running) setTimeout(mine, 0);
    const map = {};
    const page = D.hostOf(st.target.url);
    const keyOf = (host, path) => (host && host !== page ? host : '') + norm(path);
    (D.reqs ? D.reqs() : []).filter(e => e.kind === 'xhr' || e.kind === 'ws' || (e.kind === 'doc' && e.m !== 'GET')).forEach(e => {
      const k = keyOf(e.host, e.path);
      const x = (map[k] = map[k] || { key: k, host: e.host !== page ? e.host : '', path: norm(e.path), ms: new Set(), srcs: new Set(), seen: false, codes: new Set(), sample: e.url });
      x.ms.add(e.ws ? 'WS' : e.m);
      x.seen = true;
      if (e.st) x.codes.add(e.st);
    });
    (EP.code || []).forEach(c => {
      let path = c.path;
      let host = '';
      if (/^https?:/.test(path)) {
        host = D.hostOf(path);
        try {
          path = new URL(path).pathname;
        } catch {}
      }
      const k = keyOf(host, path);
      const x = (map[k] = map[k] || { key: k, host: host !== page ? host : '', path: norm(path), ms: new Set(), srcs: new Set(), seen: false, codes: new Set(), sample: /^https?:/.test(c.path) ? c.path : null });
      if (c.m) x.ms.add(c.m);
      x.srcs.add(c.src);
      x.at = x.at || c;
    });
    const items = Object.values(map).sort((a, b) => (a.seen ? 0 : 1) - (b.seen ? 0 : 1) || a.key.localeCompare(b.key));
    const ghosts = items.filter(e => !e.seen).length;
    D.EPitems = items;
    box.innerHTML = `<div class="dv-tools"><span style="padding:0 6px;color:hsl(var(--hue) 18% 66%);font-size:12px">${items.length} endpoints · ${ghosts} only in code${EP.running ? ' · reading scripts…' : ''}</span><span style="flex:1"></span><button class="dv-b" type="button" data-dv="eprescan">${lu('rotate-cw')}</button><button class="dv-b" type="button" data-dv="epcopy">${lu('copy')}Copy list</button></div><div class="dv-scroll"><div style="padding:8px 0">${items.map((e, i) => `<div class="ep-row${e.seen ? '' : ' ghost'}"><span class="mth">${[...(e.ms.size ? e.ms : new Set(['?']))].map(m => `<i class="m-${m.toLowerCase()}">${h(m)}</i>`).join('')}</span><span class="pth" title="${h(e.key)}">${e.host ? `<span class="tk-c">${h(e.host)}</span>` : ''}${h(e.path)}</span><span class="src">${e.seen ? [...e.codes].join(' ') || 'seen' : 'in code, never called'}${e.srcs.size ? ` · ${h([...e.srcs].slice(0, 2).join(', '))}` : ''}</span>${e.at ? `<button class="dv-b" type="button" data-epsrc="${i}" title="Show in the code">${lu('file-code')}</button>` : ''}<button class="dv-b" type="button" data-epforge="${i}" title="Try it in Forge">${lu('hammer')}</button></div>`).join('') || '<div class="empty">No API calls seen yet. Use the page, or reload it.</div>'}</div></div>`;
  };
  D.after.endpoints = box =>
    box.addEventListener('click', e => {
      const items = D.EPitems || [];
      const f = e.target.closest('[data-epforge]');
      const s = e.target.closest('[data-epsrc]');
      if (f) {
        const x = items[Number(f.dataset.epforge)];
        let base = '';
        try {
          base = new URL(st.target.url).origin;
        } catch {}
        const url = x.sample || (x.host ? 'https://' + x.host : base) + x.path.replace('{id}', '1');
        D.toForge({ m: [...x.ms].find(m => m !== 'WS' && m !== '?') || 'GET', url, headers: {}, body: '' });
        D.open('forge');
      }
      if (s) {
        const x = items[Number(s.dataset.epsrc)];
        D.openUrl(x.at.url, x.at.line);
      }
    });
  A.epcopy = () => D.copy((D.EPitems || []).map(e => `${[...e.ms].join(',') || '?'} ${e.host ? 'https://' + e.host : ''}${e.path}`).join('\n'), 'Endpoint list');
  A.eprescan = () => {
    EP.code = null;
    D.paint();
  };

  const TAP = { frames: [], ch: 'all', sel: null, seq: 0, hook: null };
  const TAP_HOOK = `(()=>{if(window.__nisliTapOn)return;window.__nisliTapOn=1;addEventListener('message',e=>{try{var d=e.data;var s=typeof d==='string'?d:JSON.stringify(d);if(typeof __nisliTap==='function')__nisliTap(JSON.stringify({d:s&&s.length>20000?s.slice(0,20000):s,k:typeof d==='string'?'s':'o',o:e.origin,src:e.source===window?'self':e.source===window.parent?'parent':'frame'}))}catch(x){}},true)})()`;
  const SINK_HOOK = `(()=>{if(window.__nisliSinkOn!==undefined)return;window.__nisliSinkOn=true;var rep=function(sink,v){try{if(!window.__nisliSinkOn||typeof __nisliSink!=='function')return;v=String(v);if(!v)return;var st=(new Error().stack||'').split('\\n').slice(3,6).map(function(l){return l.trim()}).join(' | ');__nisliSink(JSON.stringify({sink:sink,v:v.length>600?v.slice(0,600):v,st:st}))}catch(e){}};var wrapSet=function(proto,prop,name){var d=Object.getOwnPropertyDescriptor(proto,prop);if(!d||!d.set)return;Object.defineProperty(proto,prop,{configurable:true,enumerable:d.enumerable,get:d.get,set:function(v){rep(name,v);return d.set.call(this,v)}})};wrapSet(Element.prototype,'innerHTML','element.innerHTML');wrapSet(Element.prototype,'outerHTML','element.outerHTML');wrapSet(HTMLIFrameElement.prototype,'srcdoc','iframe.srcdoc');var iah=Element.prototype.insertAdjacentHTML;Element.prototype.insertAdjacentHTML=function(p,v){rep('insertAdjacentHTML',v);return iah.apply(this,arguments)};var dw=Document.prototype.write;Document.prototype.write=function(){rep('document.write',[].join.call(arguments,''));return dw.apply(this,arguments)};var dwl=Document.prototype.writeln;Document.prototype.writeln=function(){rep('document.writeln',[].join.call(arguments,''));return dwl.apply(this,arguments)};var F=window.Function;var NF=function(){rep('new Function',[].slice.call(arguments).join(', '));return F.apply(this,arguments)};NF.prototype=F.prototype;window.Function=NF;['setTimeout','setInterval'].forEach(function(n){var o=window[n];window[n]=function(f){if(typeof f==='string')rep(n+'(string)',f);return o.apply(this,arguments)}});var cf=Range.prototype.createContextualFragment;Range.prototype.createContextualFragment=function(v){rep('createContextualFragment',v);return cf.apply(this,arguments)};var sa=Element.prototype.setAttribute;Element.prototype.setAttribute=function(n,v){var l=String(n).toLowerCase();if(/^on/.test(l)||((l==='href'||l==='src'||l==='action'||l==='formaction')&&/^\\s*javascript:/i.test(v)))rep('setAttribute('+l+')',v);return sa.apply(this,arguments)}})()`;
  const SK = { list: [], on: true, canary: '', seq: 0, hook: null };
  D.resets.push(() => {
    TAP.frames = [];
    TAP.sel = null;
    TAP.hook = null;
    SK.list = [];
    SK.hook = null;
  });
  D.inits.push(async () => {
    await CDP.try('Runtime.addBinding', { name: '__nisliTap' });
    await CDP.try('Runtime.addBinding', { name: '__nisliSink' });
    const a = await CDP.try('Page.addScriptToEvaluateOnNewDocument', { source: TAP_HOOK });
    const b = await CDP.try('Page.addScriptToEvaluateOnNewDocument', { source: SINK_HOOK });
    TAP.hook = a && a.identifier;
    SK.hook = b && b.identifier;
    await CDP.try('Runtime.evaluate', { expression: TAP_HOOK });
    await CDP.try('Runtime.evaluate', { expression: SINK_HOOK });
    D.cleanup('hooks', [TAP.hook && { method: 'Page.removeScriptToEvaluateOnNewDocument', params: { identifier: TAP.hook } }, SK.hook && { method: 'Page.removeScriptToEvaluateOnNewDocument', params: { identifier: SK.hook } }, { method: 'Runtime.removeBinding', params: { name: '__nisliTap' } }, { method: 'Runtime.removeBinding', params: { name: '__nisliSink' } }, { method: 'Runtime.evaluate', params: { expression: 'window.__nisliSinkOn=false' } }].filter(Boolean));
  });
  CDP.on('Runtime.bindingCalled', p => {
    let x;
    try {
      x = JSON.parse(p.payload);
    } catch {
      return;
    }
    if (p.name === '__nisliTap') {
      let page = '';
      try {
        page = new URL(st.target.url).origin;
      } catch {}
      const flag = x.o && x.o !== page && x.o !== 'null' ? `from another origin (${x.o})` : '';
      TAP.frames.push({ id: ++TAP.seq, dir: 'in', ch: 'pm', at: Date.now(), data: String(x.d ?? ''), kind: x.k, from: String(x.o ?? ''), src: String(x.src ?? ''), flag });
      if (TAP.frames.length > 800) TAP.frames.shift();
      D.soon('tap');
    }
    if (p.name === '__nisliSink') {
      const v = String(x.v ?? '');
      const raw = SK.canary && v.includes(SK.canary) && /<img|onerror=|"'>/.test(v);
      SK.list.unshift({ id: ++SK.seq, sink: String(x.sink ?? ''), v, st: String(x.st ?? ''), at: Date.now(), canary: SK.canary && v.includes(SK.canary) ? (raw ? 'raw' : 'text') : '' });
      if (SK.list.length > 400) SK.list.pop();
      D.soon('sinks');
      if (raw) D.chrome();
    }
  });
  const wsFrame = dir => p => {
    const r = p.response;
    TAP.frames.push({ id: ++TAP.seq, dir, ch: 'ws', at: Date.now(), data: r.opcode === 2 ? `(binary, ${r.payloadData.length} bytes base64)` : r.payloadData, req: p.requestId, url: D.N && D.N.by.get(p.requestId) ? D.N.by.get(p.requestId).url : '' });
    if (TAP.frames.length > 800) TAP.frames.shift();
    D.soon('tap');
  };
  CDP.on('Network.webSocketFrameSent', wsFrame('out'));
  CDP.on('Network.webSocketFrameReceived', wsFrame('in'));
  const when = t => {
    const s = Math.round((Date.now() - t) / 1000);
    return s < 60 ? s + 's' : Math.round(s / 60) + 'm';
  };
  const prettyText = s => {
    try {
      return JSON.stringify(JSON.parse(s), null, 2);
    } catch {
      return s;
    }
  };
  V.tap = box => {
    const list = TAP.frames.filter(f => TAP.ch === 'all' || f.ch === TAP.ch).slice(-300);
    const sel = TAP.sel && TAP.frames.find(f => f.id === TAP.sel);
    box.innerHTML = `<div class="dv-tools"><div class="dv-chips">${[['all', 'All'], ['ws', 'WebSocket'], ['pm', 'postMessage']].map(([k, l]) => `<button class="dv-chip${TAP.ch === k ? ' on' : ''}" data-tap="${k}">${l}</button>`).join('')}</div><span style="flex:1"></span><button class="dv-b" type="button" data-dv="tapclear" title="Clear">${lu('trash')}</button></div><div class="dv-split"><div class="dv-scroll" data-tapscroll>${list.length ? `<table class="dv-table"><colgroup><col style="width:34px"><col style="width:52px"><col><col style="width:46px"></colgroup><thead><tr><th></th><th>Ch</th><th>Data</th><th>Age</th></tr></thead><tbody>${list.map(f => `<tr class="${f.flag ? 'warn' : ''}${TAP.sel === f.id ? ' sel' : ''}" data-frame="${f.id}"><td style="color:${f.dir === 'in' ? 'var(--sev-l)' : 'var(--accent)'}">${lu(f.dir === 'in' ? 'arrow-down' : 'arrow-up')}</td><td class="u">${f.ch === 'ws' ? 'WS' : 'PM'}</td><td title="${h(f.data.slice(0, 300))}">${h(f.data.slice(0, 300))}${f.flag ? ' <span style="color:var(--sev-m)">⚠</span>' : ''}</td><td class="u">${when(f.at)}</td></tr>`).join('')}</tbody></table>` : `<div class="empty">${lu('radio-tower')}<div>No WebSocket frames or postMessages yet.<br>They show up live while the page talks.</div></div>`}</div>${sel ? `<div class="dv-detail"><div class="dv-tabs"><button class="dv-tab on">${sel.ch === 'ws' ? 'WebSocket frame' : 'postMessage'}</button><span style="flex:1"></span>${sel.ch === 'pm' ? `<button class="dv-b" type="button" data-dv="tapresend" title="Post it to the page again">${lu('redo')}Resend</button>` : ''}<button class="dv-b" type="button" data-dv="tapcopy">${lu('copy')}</button><button class="dv-b" type="button" data-dv="tappin">${lu('pin')}</button></div><div class="dv-scroll"><div class="dv-kv"><div><b>Direction</b><span>${sel.dir === 'in' ? 'received' : 'sent'}</span></div>${sel.url ? `<div><b>Socket</b><span>${h(sel.url)}</span></div>` : ''}${sel.from ? `<div${sel.flag ? ' class="flag"' : ''}><b>Origin</b><span>${h(sel.from)}${sel.src ? ' · ' + h(sel.src) : ''}</span></div>` : ''}${sel.flag ? `<div class="flag"><b>Note</b><span>Check that the page verifies event.origin before trusting this.</span></div>` : ''}</div><pre class="dv-raw big">${h(prettyText(sel.data))}</pre></div></div>` : ''}</div>`;
  };
  D.after.tap = box => {
    box.addEventListener('click', e => {
      const c = e.target.closest('[data-tap]');
      if (c) {
        TAP.ch = c.dataset.tap;
        TAP.sel = null;
        return D.paint();
      }
      const r = e.target.closest('[data-frame]');
      if (r) {
        TAP.sel = TAP.sel === Number(r.dataset.frame) ? null : Number(r.dataset.frame);
        D.paint();
      }
    });
    const sc = $('[data-tapscroll]', box);
    if (sc && !TAP.sel) sc.scrollTop = sc.scrollHeight;
  };
  const tapSel = () => TAP.frames.find(f => f.id === TAP.sel);
  A.tapclear = () => {
    TAP.frames = [];
    TAP.sel = null;
    D.paint();
  };
  A.tapcopy = () => tapSel() && D.copy(tapSel().data, 'Message');
  A.tappin = () => {
    const f = tapSel();
    if (f) D.addNote({ sev: f.flag ? 'm' : 'i', title: (f.ch === 'ws' ? 'WebSocket frame ' : 'postMessage ') + f.dir, detail: f.data.slice(0, 600) + (f.flag ? ' — ' + f.flag : ''), cat: 'Tap' });
  };
  A.tapresend = async () => {
    const f = tapSel();
    if (!f) return;
    let arg = JSON.stringify(f.data);
    try {
      JSON.parse(f.data);
      if (f.kind === 'o') arg = f.data;
    } catch {}
    await CDP.try('Runtime.evaluate', { expression: `window.postMessage(${arg}, '*')` });
    D.toast('Posted to the page again');
  };

  V.sinks = box => {
    box.innerHTML = `<div class="dv-tools"><button class="tog small" role="switch" aria-checked="${SK.on}" data-dv="tracer" title="Watch risky calls"></button><span style="padding:0 6px;color:hsl(var(--hue) 18% 70%);font-size:12px">Watching innerHTML, document.write, new Function, string timers, javascript: URLs</span><span style="flex:1"></span><button class="dv-b" type="button" data-dv="sinkclear" title="Clear">${lu('trash')}</button><button class="dv-b" type="button" data-dv="trydom" title="Reload the page with a harmless test payload in its URL">${lu('crosshair')}Try a payload</button></div>${SK.list.length ? `<div class="dv-scroll"><table class="dv-table"><colgroup><col style="width:24%"><col><col style="width:30%"><col style="width:44px"></colgroup><thead><tr><th>Sink</th><th>Value that reached it</th><th>Called from</th><th>Age</th></tr></thead><tbody>${SK.list.map(s => `<tr class="${s.canary === 'raw' ? 'bad' : s.canary ? 'warn' : ''}"><td><span class="tk-t">${h(s.sink)}</span></td><td title="${h(s.v)}">${h(s.v.slice(0, 200))}${s.canary === 'raw' ? ' <span class="sev h">unescaped payload</span>' : s.canary ? ' <span class="sev m">payload</span>' : ''}</td><td class="u" title="${h(s.st)}">${h(s.st.split(' | ')[0].replace(/^at\s+/, ''))}</td><td class="u">${when(s.at)}</td></tr>`).join('')}</tbody></table></div>` : `<div class="empty">${lu('syringe')}<div>Nothing has gone through a risky call yet.<br>Use the page, or press <b>Try a payload</b> to reload it with a marked test string in every URL parameter.</div></div>`}`;
  };
  A.tracer = async () => {
    SK.on = !SK.on;
    await CDP.try('Runtime.evaluate', { expression: `window.__nisliSinkOn=${SK.on}` });
    D.paint();
  };
  A.sinkclear = () => {
    SK.list = [];
    D.paint();
  };
  A.trydom = async () => {
    SK.canary = 'nsl' + Math.random().toString(36).slice(2, 7);
    const payload = `"'><img src=x onerror=0>${SK.canary}`;
    let u;
    try {
      u = new URL(st.target.url);
    } catch {
      return;
    }
    if ([...u.searchParams.keys()].length) [...u.searchParams.keys()].forEach(k => u.searchParams.set(k, payload));
    else ['q', 'search', 'query', 'id', 'redirect'].forEach(k => u.searchParams.set(k, payload));
    u.hash = encodeURIComponent(payload);
    await CDP.try('Page.navigate', { url: u.href });
    D.toast(`Reloaded with test marker ${SK.canary}`);
    D.testing('Payload', true);
    setTimeout(() => D.testing('Payload', false), 8000);
  };
  const prevBadge = D.badge;
  D.badge = id => (id === 'secrets' ? (SEC.list || []).filter(s => s.sev === 'h').length : id === 'xray' ? (X.list || []).filter(f => f.sev === 'h').length : id === 'sinks' ? SK.list.filter(s => s.canary === 'raw').length : prevBadge ? prevBadge(id) : 0);

  const DETECT = `(()=>{const o=[];const add=(g,n,v,via)=>o.push([g,n,v||'',via||'']);const w=window;try{if(w.React&&w.React.version)add('Frontend','React',w.React.version,'window.React');else if(w.__REACT_DEVTOOLS_GLOBAL_HOOK__&&w.__REACT_DEVTOOLS_GLOBAL_HOOK__.renderers&&w.__REACT_DEVTOOLS_GLOBAL_HOOK__.renderers.size)add('Frontend','React',[...w.__REACT_DEVTOOLS_GLOBAL_HOOK__.renderers.values()][0].version,'renderer');else if(document.querySelector('[data-reactroot],#__next,#root[data-reactroot]')||[...document.querySelectorAll('body *')].slice(0,200).some(e=>Object.keys(e).some(k=>k.startsWith('__react'))))add('Frontend','React','','DOM');if(w.__NEXT_DATA__)add('Frontend','Next.js',w.next&&w.next.version||'','__NEXT_DATA__');if(w.__NUXT__||w.$nuxt)add('Frontend','Nuxt','','__NUXT__');if(w.Vue)add('Frontend','Vue',w.Vue.version,'window.Vue');else if(document.querySelector('[data-v-app]')||w.__VUE__)add('Frontend','Vue','','DOM');const ng=document.querySelector('[ng-version]');if(ng)add('Frontend','Angular',ng.getAttribute('ng-version'),'ng-version');else if(w.angular)add('Frontend','AngularJS',w.angular.version&&w.angular.version.full,'window.angular');if(document.querySelector('[class*="svelte-"]'))add('Frontend','Svelte','','classes');if(w.__remixContext)add('Frontend','Remix','','__remixContext');if(w.___gatsby)add('Frontend','Gatsby','','___gatsby');if(document.querySelector('astro-island'))add('Frontend','Astro','','astro-island');if(w.Ember)add('Frontend','Ember',w.Ember.VERSION,'window.Ember');if(w.Alpine)add('Frontend','Alpine.js',w.Alpine.version,'window.Alpine');if(w.htmx)add('Frontend','htmx',w.htmx.version,'window.htmx');if(w.jQuery)add('Libraries','jQuery',w.jQuery.fn&&w.jQuery.fn.jquery,'window.jQuery');if(w._&&w._.VERSION)add('Libraries','Lodash',w._.VERSION,'window._');if(w.bootstrap||document.querySelector('link[href*="bootstrap"]'))add('Libraries','Bootstrap',w.bootstrap&&w.bootstrap.Tooltip&&w.bootstrap.Tooltip.VERSION,'');if([...document.querySelectorAll('[class]')].slice(0,300).some(e=>/\\b(flex|grid|px|py|mt|text)-[\\w-]+\\b.*\\b(md|lg):/.test(e.className)))add('Libraries','Tailwind CSS','','class names');if(w.Shopify)add('CMS','Shopify','','window.Shopify');const gen=document.querySelector('meta[name=generator]');if(gen)add('CMS',gen.content.split(' ')[0],gen.content.split(' ').slice(1).join(' '),'meta generator');if(document.querySelector('link[href*="wp-content"],script[src*="wp-content"]'))add('CMS','WordPress','','wp-content');if(w.Drupal)add('CMS','Drupal','','window.Drupal');if(w.gtag||w.ga||w.GoogleAnalyticsObject)add('Analytics','Google Analytics','','gtag/ga');if(w.google_tag_manager)add('Analytics','Google Tag Manager','','google_tag_manager');if(w.fbq)add('Analytics','Meta Pixel','','fbq');if(w.hj)add('Analytics','Hotjar','','hj');if(w.posthog)add('Analytics','PostHog','','posthog');if(w.mixpanel)add('Analytics','Mixpanel','','mixpanel');if(w.Sentry||w.__SENTRY__)add('Analytics','Sentry','','Sentry');if(w.Intercom)add('Analytics','Intercom','','Intercom');if(w.Stripe)add('Payments','Stripe.js','','window.Stripe');if(w.grecaptcha)add('Security','reCAPTCHA','','grecaptcha');if(w.turnstile)add('Security','Cloudflare Turnstile','','turnstile');if(w.hcaptcha)add('Security','hCaptcha','','hcaptcha');if(w.webpackChunk||Object.keys(w).some(k=>k.startsWith('webpackChunk')))add('Build','Webpack','','webpackChunk');if(document.querySelector('script[type=module][src*="/@vite/"],script[src*="/assets/index-"]'))add('Build','Vite','','asset names');}catch(e){}return o})()`;
  const STK = { list: null };
  D.resets.push(() => (STK.list = null));
  CDP.on('Page.loadEventFired', () => (STK.list = null));
  async function detect() {
    const r = await CDP.try('Runtime.evaluate', { expression: DETECT, returnByValue: true });
    const out = r && r.result ? r.result.value || [] : [];
    const doc = D.mainDoc && D.mainDoc();
    const hd = doc ? doc.rawRs || doc.rs || {} : {};
    const H = (k, g, n, f) => hd[k] && out.push([g, n || hd[k].split('/')[0], f ? f(hd[k]) : (hd[k].split('/')[1] || ''), k]);
    H('server', 'Server');
    H('x-powered-by', 'Backend');
    if (hd['x-aspnet-version']) out.push(['Backend', 'ASP.NET', hd['x-aspnet-version'], 'x-aspnet-version']);
    if (hd['cf-ray']) out.push(['Delivery', 'Cloudflare', '', 'cf-ray']);
    if (hd['x-vercel-id']) out.push(['Delivery', 'Vercel', '', 'x-vercel-id']);
    if (hd['x-nf-request-id']) out.push(['Delivery', 'Netlify', '', 'x-nf-request-id']);
    if (hd['x-amz-cf-id']) out.push(['Delivery', 'Amazon CloudFront', '', 'x-amz-cf-id']);
    if (hd['x-served-by'] && /cache/.test(hd['x-served-by'])) out.push(['Delivery', 'Fastly', '', 'x-served-by']);
    if (hd['x-github-request-id']) out.push(['Delivery', 'GitHub Pages', '', 'x-github-request-id']);
    if (hd['x-akamai-transformed'] || hd['akamai-grn']) out.push(['Delivery', 'Akamai', '', 'header']);
    if (hd['via'] && /varnish/i.test(hd['via'])) out.push(['Delivery', 'Varnish', '', 'via']);
    const ck = D.cookies ? await D.cookies() : [];
    const names = ck.map(c => c.name);
    const C = (re, g, n) => names.some(x => re.test(x)) && out.push([g, n, '', 'cookie ' + names.find(x => re.test(x))]);
    C(/^PHPSESSID$/, 'Backend', 'PHP');
    C(/^JSESSIONID$/, 'Backend', 'Java');
    C(/^ASP\.NET_SessionId$/, 'Backend', 'ASP.NET');
    C(/^laravel_session$/, 'Backend', 'Laravel');
    C(/^csrftoken$/, 'Backend', 'Django');
    C(/^_.*_session$/, 'Backend', 'Ruby on Rails');
    C(/^connect\.sid$/, 'Backend', 'Express');
    C(/^__cf_bm$/, 'Security', 'Cloudflare Bot Management');
    const seen = new Set();
    STK.list = out.filter(x => !seen.has(x[0] + x[1]) && seen.add(x[0] + x[1]));
    D.soon('stack');
  }
  const ICON = { Frontend: 'code-xml', Libraries: 'boxes', CMS: 'file-code', Backend: 'server', Server: 'server', Delivery: 'globe-lock', Analytics: 'activity', Payments: 'wallet', Security: 'shield', Build: 'hammer' };
  V.stack = box => {
    if (!STK.list) {
      setTimeout(detect, 0);
      box.innerHTML = `<div class="dv-off">${lu('boxes')}<div>Looking at the page…</div></div>`;
      return;
    }
    const groups = {};
    STK.list.forEach(([g, n, v, via]) => (groups[g] = groups[g] || []).push([n, v, via]));
    box.innerHTML = `<div class="dv-tools"><span style="padding:0 6px;color:hsl(var(--hue) 18% 66%);font-size:12px">Detected from the page, its headers and cookies. Nothing is sent anywhere.</span><span style="flex:1"></span><button class="dv-b" type="button" data-dv="stackrescan">${lu('rotate-cw')}</button></div><div class="dv-scroll"><div class="dv-cards">${Object.entries(groups).map(([g, items]) => `<section class="dv-card"><header>${lu(ICON[g] || 'boxes')}<b>${h(g)}</b></header>${items.map(([n, v, via]) => `<p style="display:flex;align-items:center;gap:8px"><b style="color:var(--vapor);font-weight:600">${h(n)}</b>${v ? `<span style="font-family:var(--mono);font-size:11px;color:var(--accent)">${h(v)}</span>` : ''}<span style="margin-left:auto;color:hsl(var(--hue) 16% 56%);font-family:var(--mono);font-size:11px">${h(via)}</span></p>`).join('')}</section>`).join('') || `<div class="empty">${lu('boxes')}<div>Nothing recognisable. It may be hand-written, or reload the page so headers are captured.</div></div>`}</div></div>`;
  };
  A.stackrescan = () => {
    STK.list = null;
    D.paint();
  };
})();
