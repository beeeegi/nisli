(() => {
  'use strict';
  const { st, h, lu, $, $$, views: V, acts: A, store } = D;
  const LH = 18;
  const S = { scripts: new Map(), docs: new Map(), file: null, text: new Map(), bps: new Map(), paused: null, frame: 0, scopes: new Map(), open: new Map(), exc: store.get('pause-exc', 'none'), active: true, q: '', pretty: new Set(), fq: '', fhits: [], fhit: 0, xhr: [], evbp: new Set(), goto: null };
  D.S = S;

  CDP.on('Debugger.scriptParsed', p => {
    S.scripts.set(p.scriptId, { sid: p.scriptId, url: p.url, start: p.startLine, col: p.startColumn, end: p.endLine, len: p.length, map: p.sourceMapURL, module: p.isModule, ctx: p.executionContextId, embedder: p.embedderName });
    if (D.onScript) D.onScript(p);
    D.soon('sources');
  });
  CDP.on('Debugger.paused', async p => {
    S.paused = p;
    S.frame = 0;
    S.scopes.clear();
    const f = p.callFrames[0];
    if (f) openLoc(f.location, true);
    CDP.try('Overlay.setPausedInDebuggerMessage', { message: 'Paused in Nisli DevTools' });
    D.testing('Debugger', true);
    if (st.view !== 'sources') D.open('sources');
    else D.paint();
    loadScopes(0);
  });
  CDP.on('Debugger.resumed', () => {
    S.paused = null;
    S.scopes.clear();
    CDP.try('Overlay.setPausedInDebuggerMessage', {});
    D.testing('Debugger', false);
    D.soon('sources');
  });
  const frames = new Map();
  const dropDoc = id => {
    const u = frames.get(id);
    const d = S.docs.get(u);
    frames.delete(id);
    if (!d || d.frame !== id) return;
    const o = [...frames].find(x => x[1] === u);
    if (o) d.frame = o[0];
    else S.docs.delete(u);
  };
  const addDoc = f => {
    if (!/^https?:/.test(f.url)) return;
    frames.set(f.id, f.url);
    if (S.docs.has(f.url)) return;
    S.docs.set(f.url, { url: f.url, frame: f.id });
    S.text.delete('doc:' + f.url);
    fileState.delete('doc:' + f.url);
    fileState.delete('doc:' + f.url + '|p');
  };
  CDP.on('Page.frameNavigated', p => {
    if (p.frame.parentId) {
      dropDoc(p.frame.id);
      addDoc(p.frame);
      return D.soon('sources');
    }
    S.scripts.clear();
    S.text.clear();
    fileState.clear();
    S.docs.clear();
    frames.clear();
    S.docs.set(p.frame.url, { url: p.frame.url, frame: p.frame.id });
    D.soon('sources');
  });
  CDP.on('Page.frameDetached', p => {
    dropDoc(p.frameId);
    D.soon('sources');
  });

  D.resets.push(() => {
    S.scripts.clear();
    S.docs.clear();
    frames.clear();
    S.text.clear();
    fileState.clear();
    S.file = null;
    S.paused = null;
    S.scopes.clear();
    S.open.clear();
    S.bps.clear();
    S.xhr = [];
    S.evbp.clear();
  });
  D.inits.push(async () => {
    await CDP.try('Page.enable');
    await CDP.try('Debugger.enable', { maxScriptsCacheSize: 100000000 });
    await CDP.try('Debugger.setPauseOnExceptions', { state: S.exc });
    await CDP.try('DOMDebugger.setBreakpointsActive', { active: true });
    const tree = await CDP.try('Page.getFrameTree');
    if (tree) S.docs.set(tree.frameTree.frame.url, { url: tree.frameTree.frame.url, frame: tree.frameTree.frame.id });
    const walk = t => (t.childFrames || []).forEach(c => (addDoc(c.frame), walk(c)));
    if (tree) walk(tree.frameTree);
    D.cleanup('debugger', [{ method: 'Debugger.resume' }, { method: 'Debugger.disable' }, { method: 'Overlay.setPausedInDebuggerMessage', params: {} }]);
  });

  D.scriptUrl = sid => (S.scripts.get(String(sid)) || {}).url || '';
  const fileName = u => {
    if (!u) return '(anonymous)';
    try {
      const x = new URL(u);
      return (x.pathname.split('/').pop() || x.host + '/') + (x.search ? x.search.slice(0, 30) : '');
    } catch {
      return u.slice(0, 60);
    }
  };
  function files() {
    const out = [];
    const docUrls = new Set(S.docs.keys());
    for (const d of S.docs.values()) out.push({ kind: 'doc', key: 'doc:' + d.url, url: d.url, frame: d.frame });
    const seen = new Set();
    for (const s of S.scripts.values()) {
      if (!s.url || docUrls.has(s.url) || seen.has(s.url) || s.url.startsWith('chrome-extension:') && !S.showExt) continue;
      seen.add(s.url);
      out.push({ kind: 'js', key: 'js:' + s.sid, url: s.url, sid: s.sid });
    }
    if (D.sheets)
      for (const sh of D.sheets.values()) {
        if (sh.isInline || !sh.sourceURL || seen.has(sh.sourceURL)) continue;
        seen.add(sh.sourceURL);
        out.push({ kind: 'css', key: 'css:' + sh.styleSheetId, url: sh.sourceURL, sheet: sh.styleSheetId });
      }
    return out;
  }
  async function textOf(f) {
    if (S.text.has(f.key)) return S.text.get(f.key);
    let t = '';
    if (f.kind === 'js') t = ((await CDP.try('Debugger.getScriptSource', { scriptId: f.sid })) || {}).scriptSource || '';
    else if (f.kind === 'css') t = ((await CDP.try('CSS.getStyleSheetText', { styleSheetId: f.sheet })) || {}).text || '';
    else {
      const r = await CDP.try('Page.getResourceContent', { frameId: f.frame, url: f.url });
      t = r ? (r.base64Encoded ? atob(r.content) : r.content) : '';
    }
    S.text.set(f.key, t);
    return t;
  }
  D.sourceText = textOf;
  D.allScripts = () => files().filter(f => f.kind !== 'css');

  const KW = /^(?:const|let|var|function|return|async|await|export|import|from|new|if|else|for|of|in|while|do|switch|case|break|continue|try|catch|finally|throw|class|extends|super|this|typeof|instanceof|void|delete|yield|default|static|get|set|null|undefined|true|false)$/;
  function hiJs(line, state) {
    let out = '';
    let i = 0;
    const n = line.length;
    if (n > 3000) return { html: h(line.slice(0, 3000)) + '<span class="tk-c"> … (line cut, use pretty print)</span>', state };
    while (i < n) {
      if (state.c) {
        const e = line.indexOf('*/', i);
        const end = e < 0 ? n : e + 2;
        out += `<span class="tk-c">${h(line.slice(i, end))}</span>`;
        i = end;
        if (e >= 0) state.c = false;
        continue;
      }
      if (state.t) {
        let j = i;
        while (j < n && line[j] !== '`') j += line[j] === '\\' ? 2 : 1;
        out += `<span class="tk-s">${h(line.slice(i, Math.min(n, j + 1)))}</span>`;
        if (j < n) state.t = false;
        i = j + 1;
        continue;
      }
      const ch = line[i];
      if (ch === '/' && line[i + 1] === '/') {
        out += `<span class="tk-c">${h(line.slice(i))}</span>`;
        break;
      }
      if (ch === '/' && line[i + 1] === '*') {
        state.c = true;
        continue;
      }
      if (ch === '"' || ch === "'") {
        let j = i + 1;
        while (j < n && line[j] !== ch) j += line[j] === '\\' ? 2 : 1;
        out += `<span class="tk-s">${h(line.slice(i, j + 1))}</span>`;
        i = j + 1;
        continue;
      }
      if (ch === '`') {
        state.t = true;
        out += '<span class="tk-s">`</span>';
        i++;
        continue;
      }
      const w = /^[A-Za-z_$][\w$]*/.exec(line.slice(i, i + 64));
      if (w) {
        out += KW.test(w[0]) ? `<span class="tk-k">${w[0]}</span>` : line[i + w[0].length] === '(' ? `<span class="tk-f">${w[0]}</span>` : h(w[0]);
        i += w[0].length;
        continue;
      }
      const num = /^\d[\d._xXa-fA-FeEn]*/.exec(line.slice(i, i + 40));
      if (num) {
        out += `<span class="tk-n">${num[0]}</span>`;
        i += num[0].length;
        continue;
      }
      out += h(ch);
      i++;
    }
    return { html: out, state };
  }
  function hiCss(line, state) {
    if (state.c || line.includes('/*')) return { html: `<span class="tk-c">${h(line)}</span>`, state: { c: state.c ? !line.includes('*/') : line.includes('/*') && !line.includes('*/') } };
    const m = /^(\s*)([\w-]+)(\s*:)(.*)$/.exec(line);
    if (m && !line.trim().endsWith('{')) return { html: `${m[1]}<span class="tk-a">${h(m[2])}</span>${h(m[3])}<span class="tk-s">${h(m[4])}</span>`, state };
    return { html: line.includes('{') ? `<span class="tk-t">${h(line)}</span>` : h(line), state };
  }
  function hiHtml(line, state) {
    if (state.js) {
      if (/<\/script>/i.test(line)) {
        state.js = false;
        return { html: h(line).replace(/(&lt;\/?[a-z][\w-]*)/gi, '<span class="tk-t">$1</span>'), state };
      }
      return hiJs(line, state);
    }
    if (/<script\b[^>]*>(?!.*<\/script>)/i.test(line) && !/src=/.test(line)) state.js = true;
    return { html: h(line).replace(/(&lt;\/?[a-z][\w-]*)/gi, '<span class="tk-t">$1</span>').replace(/([\w-]+)=(&quot;[^&]*&quot;)/g, '<span class="tk-a">$1</span>=<span class="tk-s">$2</span>'), state };
  }

  function pretty(src) {
    const done = [];
    let cur = '';
    let ind = 0;
    const map = [];
    let line = 0;
    let col = 0;
    let olin = 0;
    let ocol = 0;
    let lineStart = true;
    let q = null;
    let esc = false;
    let paren = 0;
    const nl = () => {
      let end = cur.length;
      while (end > 0 && (cur[end - 1] === ' ' || cur[end - 1] === '\t')) end--;
      done.push(cur.slice(0, end));
      cur = '  '.repeat(Math.max(0, ind));
      line++;
      lineStart = true;
    };
    const blank = () => done.length > 0 && !/\S/.test(cur);
    for (let i = 0; i < src.length; i++) {
      const c = src[i];
      if (lineStart) {
        map[line] = [olin, ocol];
        lineStart = false;
      }
      if (c === '\n') {
        olin++;
        ocol = 0;
      } else ocol++;
      if (q) {
        if (c === '\n') {
          done.push(cur);
          cur = '';
          line++;
          lineStart = true;
        } else cur += c;
        if (esc) esc = false;
        else if (c === '\\') esc = true;
        else if (c === q) q = null;
        continue;
      }
      if (c === '"' || c === "'" || c === '`') {
        q = c;
        cur += c;
        continue;
      }
      if (c === '/' && src[i + 1] === '/') {
        const e = src.indexOf('\n', i);
        const end = e < 0 ? src.length : e;
        cur += src.slice(i, end);
        ocol += end - i - 1;
        i = end - 1;
        continue;
      }
      if (c === '/' && src[i + 1] === '*') {
        const e = src.indexOf('*/', i + 2);
        const end = e < 0 ? src.length : e + 2;
        const ls = src.slice(i, end).split('\n');
        cur += ls[0];
        for (let k = 1; k < ls.length; k++) {
          done.push(cur);
          cur = ls[k];
          map[++line] = [olin + k, 0];
        }
        if (ls.length > 1) {
          olin += ls.length - 1;
          ocol = ls[ls.length - 1].length;
        } else ocol += ls[0].length - 1;
        i = end - 1;
        continue;
      }
      if (c === '\n' || c === '\r') {
        continue;
      }
      if (c === '(') paren++;
      if (c === ')') paren = Math.max(0, paren - 1);
      if (c === '{') {
        cur += '{';
        ind++;
        nl();
        continue;
      }
      if (c === '}') {
        ind = Math.max(0, ind - 1);
        if (!blank()) nl();
        else cur = cur.replace(/[ \t]*$/, '  '.repeat(ind));
        if (lineStart) {
          map[line] = [olin, ocol - 1];
          lineStart = false;
        }
        cur += '}';
        if (src[i + 1] !== ';' && src[i + 1] !== ',' && src[i + 1] !== ')' && src[i + 1] !== '.') nl();
        continue;
      }
      if (c === ';' && paren === 0) {
        cur += ';';
        nl();
        continue;
      }
      if ((c === ' ' || c === '\t') && blank()) continue;
      cur += c;
    }
    if (lineStart) map[line] = [olin, ocol];
    return { text: done.concat(cur).join('\n'), map };
  }

  const fileState = new Map();
  async function show(f, line, hot, col) {
    S.file = f;
    S.goto = line != null ? { line, col, hot } : null;
    S.fhits = [];
    if (st.view === 'sources') D.paint();
    await textOf(f);
    D.paint();
  }
  function openLoc(loc, hot) {
    const s = S.scripts.get(loc.scriptId);
    if (!s) return;
    const doc = S.docs.get(s.url);
    const f = doc ? { kind: 'doc', key: 'doc:' + doc.url, url: doc.url, frame: doc.frame } : { kind: 'js', key: 'js:' + s.sid, url: s.url, sid: s.sid };
    show(f, loc.lineNumber, hot, loc.columnNumber);
  }
  D.openScript = (sid, line) => {
    D.open('sources');
    openLoc({ scriptId: String(sid), lineNumber: line || 0 });
  };
  D.openUrl = (url, line) => {
    const f = files().find(x => x.url === url);
    D.open('sources');
    if (f) show(f, (line || 0) + (f.sid ? S.scripts.get(f.sid).start : 0));
    else D.toast('That file is not loaded any more');
  };
  D.openSheet = (sheetId, line) => {
    const sh = D.sheets && D.sheets.get(sheetId);
    if (!sh) return;
    D.open('sources');
    if (sh.isInline) {
      const doc = S.docs.get(sh.sourceURL);
      if (doc) return show({ kind: 'doc', key: 'doc:' + doc.url, url: doc.url, frame: doc.frame }, (sh.startLine || 0) + (line || 0));
    }
    show({ kind: 'css', key: 'css:' + sheetId, url: sh.sourceURL, sheet: sheetId }, line || 0);
  };

  function lines() {
    const f = S.file;
    if (!f || !S.text.has(f.key)) return null;
    const key = f.key + (S.pretty.has(f.key) ? '|p' : '');
    if (fileState.has(key)) return fileState.get(key);
    let text = S.text.get(f.key);
    let map = null;
    if (S.pretty.has(f.key)) {
      const p = pretty(text);
      text = p.text;
      map = p.map;
    }
    const ls = text.split('\n');
    const hi = f.kind === 'css' ? hiCss : f.kind === 'doc' ? hiHtml : hiJs;
    const states = [];
    let state = {};
    const s = f.kind === 'js' && S.scripts.get(f.sid);
    const out = { ls, map, html: new Array(ls.length), hi, states, off: s ? [s.start, s.col] : [0, 0] };
    for (let i = 0; i < ls.length; i++) {
      states[i] = { ...state };
      if (ls.length < 60000) state = { ...hi(ls[i], { ...state }).state };
    }
    fileState.set(key, out);
    return out;
  }
  const pos = (L, i) => {
    const [o, c] = (L.map && L.map[i]) || [i, 0];
    return [o + L.off[0], o ? c : c + L.off[1]];
  };
  const prettyLine = (L, o, c = 0) => {
    if (o === L.off[0]) c -= L.off[1];
    o -= L.off[0];
    if (!L.map) return o;
    let best = 0;
    for (let i = 0; i < L.map.length; i++) if (L.map[i] && (L.map[i][0] < o || (L.map[i][0] === o && L.map[i][1] <= c))) best = i;
    return best;
  };
  const bpsOf = url => S.bps.get(url) || new Map();
  const bpLine = (L, k) => prettyLine(L, ...k.split(':').map(Number));

  function renderLines(scroll) {
    const code = $('.code', scroll);
    const L = lines();
    if (!code || !L) return;
    const top = scroll.scrollTop;
    const from = Math.max(0, Math.floor(top / LH) - 30);
    const to = Math.min(L.ls.length, Math.ceil((top + scroll.clientHeight) / LH) + 30);
    if (code.dataset.range === `${from}-${to}-${S.paintSeq}`) return;
    code.dataset.range = `${from}-${to}-${S.paintSeq}`;
    const bps = new Set([...bpsOf(S.file.url).keys()].map(k => bpLine(L, k)));
    const here = hereLine(L);
    const marks = new Set(S.fhits);
    let html = '';
    for (let i = from; i < to; i++) {
      if (L.html[i] == null) L.html[i] = L.hi(L.ls[i], { ...L.states[i] }).html;
      html += `<div class="ln${bps.has(i) ? ' bp' : ''}${here === i ? ' here' : ''}${marks.has(i) ? ' mark' : ''}" style="top:${i * LH}px" data-line="${i}"><span class="no" title="${bps.has(i) ? 'Remove breakpoint' : 'Set a breakpoint'}">${i + 1}</span><span class="tx">${L.html[i] || ' '}</span></div>`;
    }
    code.innerHTML = html;
  }
  function hereLine(L) {
    if (!S.paused) return -1;
    const f = S.paused.callFrames[S.frame];
    if (!f) return -1;
    const s = S.scripts.get(f.location.scriptId);
    if (!s || s.url !== S.file.url) return -1;
    return prettyLine(L, f.location.lineNumber, f.location.columnNumber);
  }

  function treeHTML(list) {
    return list
      .map(p => {
        const v = p.value;
        const kids = v && v.objectId && S.open.get(v.objectId);
        return `<div class="var"><span class="k">${h(p.name)}</span>: ${valShort(v)}${kids && kids !== 'loading' ? `<div class="tree">${treeHTML(kids)}</div>` : ''}</div>`;
      })
      .join('');
  }
  function valShort(v) {
    if (!v) return '<span class="vu">undefined</span>';
    if (v.type === 'string') return `<span class="vs">'${h(v.value.length > 80 ? v.value.slice(0, 80) + '…' : v.value)}'</span>`;
    if (v.type === 'number' || v.type === 'bigint') return `<span class="vn">${h(v.unserializableValue || v.value || v.description)}</span>`;
    if (v.type === 'boolean') return `<span class="vb">${v.value}</span>`;
    if (v.type === 'undefined') return '<span class="vu">undefined</span>';
    if (v.subtype === 'null') return '<span class="vu">null</span>';
    if (v.objectId) return `<span class="obj" data-sobj="${h(v.objectId)}">${h((v.description || v.type).split('\n')[0].slice(0, 80))}</span>`;
    return h(v.description || v.value);
  }
  async function loadScopes(i) {
    const f = S.paused && S.paused.callFrames[i];
    if (!f) return;
    for (const sc of f.scopeChain) {
      if (sc.type === 'global' || S.scopes.has(sc.object.objectId)) continue;
      S.scopes.set(sc.object.objectId, 'loading');
      const r = await CDP.try('Runtime.getProperties', { objectId: sc.object.objectId, ownProperties: true, generatePreview: true });
      S.scopes.set(sc.object.objectId, r ? r.result : []);
    }
    D.soon('sources');
  }
  function dbgHTML() {
    const p = S.paused;
    if (!p) return '';
    const reason = { other: 'paused', exception: 'paused on exception', promiseRejection: 'paused on promise rejection', DOM: 'paused on DOM change', EventListener: 'paused on event', XHR: 'paused on fetch / XHR', debugCommand: 'paused', instrumentation: 'paused on timer', assert: 'paused on assert' }[p.reason] || 'paused';
    const f = p.callFrames[S.frame];
    return `<div class="dbg"><div class="dbg-bar">${lu('pause')}<b>${h(reason[0].toUpperCase() + reason.slice(1))}</b>${p.reason === 'exception' && p.data && p.data.description ? `<span style="color:var(--sev-h);overflow:hidden;text-overflow:ellipsis;white-space:nowrap">${h(p.data.description.split('\n')[0])}</span>` : ''}<span class="sp"></span><button class="dv-b solid" type="button" data-dv="dresume" title="Resume   F8">${lu('play')}</button><button class="dv-b" type="button" data-dv="dover" title="Step over   F10">${lu('redo')}</button><button class="dv-b" type="button" data-dv="dinto" title="Step into   F11">${lu('arrow-down')}</button><button class="dv-b" type="button" data-dv="dout" title="Step out   Shift F11">${lu('arrow-up')}</button></div><div class="dbg-cols"><div data-keepscroll><h4>Call stack</h4>${p.callFrames.map((c, i) => `<button type="button" class="fr${i === S.frame ? ' on' : ''}" data-frame="${i}">${h(c.functionName || '(anonymous)')}<span>${h(fileName(c.url || D.scriptUrl(c.location.scriptId)))}:${c.location.lineNumber + 1}</span></button>`).join('')}</div><div data-keepscroll><h4>Scope</h4>${f ? f.scopeChain.map(sc => { const list = S.scopes.get(sc.object.objectId); return `<div class="var"><span class="obj" data-scope="${h(sc.object.objectId)}" style="color:var(--dv-dim)">${h(sc.type === 'local' ? 'Local' : sc.type === 'global' ? 'Global' : sc.type[0].toUpperCase() + sc.type.slice(1))}${sc.name ? ' ' + h(sc.name) : ''}</span>${list && list !== 'loading' ? `<div class="tree">${treeHTML(list.slice(0, 200))}</div>` : ''}</div>`; }).join('') : ''}</div></div></div>`;
  }

  V.sources = box => {
    const all = files();
    const fq = S.q.toLowerCase();
    const groups = {};
    all.filter(f => !fq || f.url.toLowerCase().includes(fq)).forEach(f => {
      const g = f.kind === 'css' ? 'Styles' : D.hostOf(f.url) || (f.url.startsWith('file:') ? 'Files' : 'Other');
      (groups[g] = groups[g] || []).push(f);
    });
    const cur = S.file;
    const L = cur ? lines() : null;
    const narrow = D.dev.getBoundingClientRect().width < 640;
    const isPretty = cur && S.pretty.has(cur.key);
    const p = S.paused;
    box.innerHTML = `<div class="dv-tools"><button class="dv-b${p ? ' solid' : ''}" type="button" data-dv="${p ? 'dresume' : 'dpause'}" title="${p ? 'Resume   F8' : 'Pause the page   F8'}">${lu(p ? 'play' : 'pause')}</button><button class="dv-b" type="button" data-dv="dover" title="Step over   F10"${p ? '' : ' disabled'}>${lu('redo')}</button><button class="dv-b" type="button" data-dv="dinto" title="Step into   F11"${p ? '' : ' disabled'}>${lu('arrow-down')}</button><button class="dv-b" type="button" data-dv="dout" title="Step out   Shift F11"${p ? '' : ' disabled'}>${lu('arrow-up')}</button><span class="sep" style="width:1px;height:16px;background:var(--dv-line-2);margin:0 4px"></span><button class="dv-b${S.active ? '' : ' on'}" type="button" data-dv="dactive" title="${S.active ? 'Turn all breakpoints off' : 'Turn breakpoints back on'}">${lu('circle-dot')}${S.active ? '' : 'Off'}</button><select class="dv-sel" data-exc title="Pause on exceptions"><option value="none"${S.exc === 'none' ? ' selected' : ''}>Exceptions: ignore</option><option value="uncaught"${S.exc === 'uncaught' ? ' selected' : ''}>Pause on uncaught</option><option value="all"${S.exc === 'all' ? ' selected' : ''}>Pause on all</option></select><select class="dv-sel" data-evbp title="Pause when an event fires"><option value="">Pause on event…</option>${['click', 'input', 'keydown', 'submit', 'message', 'load', 'setTimeout', 'setInterval', 'requestAnimationFrame'].map(x => `<option value="${x}">${S.evbp.has(x) ? '✓ ' : ''}${x}</option>`).join('')}</select><button class="dv-b${S.xhr.length ? ' on' : ''}" type="button" data-dv="dxhr" title="Pause when a fetch or XHR URL contains some text">${lu('activity')}XHR${S.xhr.length ? ' ' + S.xhr.length : ''}</button></div>
<div class="src-wrap${narrow ? ' narrow' : ''}"><div class="src-files" data-keepscroll><div class="el-bar" style="height:30px;padding:0 8px"><span class="fi">${lu('search')}</span><input class="dv-in" data-keep="srcq" placeholder="Filter files" value="${h(S.q)}" spellcheck="false"></div>${Object.entries(groups).map(([g, list]) => `<div class="grp">${lu(g === 'Styles' ? 'palette' : 'globe')}${h(g)}</div>${list.map(f => `<button type="button" class="${cur && cur.key === f.key ? 'on' : ''}" data-file="${h(f.key)}" title="${h(f.url)}">${lu(f.kind === 'css' ? 'palette' : f.kind === 'doc' ? 'file' : 'file-code')}<span>${h(f.kind === 'doc' ? fileName(f.url) || '(index)' : fileName(f.url))}</span></button>`).join('')}`).join('') || '<div class="scan-note">No scripts yet. Reload the page to see everything it loads.</div>'}</div>
<div class="src-main">${cur ? `<div class="src-name"><b title="${h(cur.url)}">${h(cur.url)}</b><span class="sp"></span><div class="dv-find" style="height:24px;max-width:180px">${lu('search')}<input data-keep="srcfind" data-find placeholder="Find in file" value="${h(S.fq)}" spellcheck="false"></div>${S.fq ? `<span class="cnt" style="font-size:11px">${S.fhits.length ? `${S.fhit + 1}/${S.fhits.length}` : '0'}</span>` : ''}${cur.kind !== 'css' ? `<button class="dv-b${isPretty ? ' on' : ''}" type="button" data-dv="dpretty" title="Pretty print">{ }</button>` : ''}<button class="dv-b" type="button" data-dv="dcopysrc" title="Copy the whole file">${lu('copy')}</button></div><div class="dv-scroll" data-code-scroll>${L ? `<div class="code" style="height:${L.ls.length * LH}px"></div>` : '<div class="scan-note">Loading…</div>'}</div>` : `<div class="empty">${lu('file-code')}<div>Pick a file on the left.<br>Click a line number to pause there.</div></div>`}${dbgHTML()}</div></div>`;
  };
  D.after.sources = box => {
    S.paintSeq = (S.paintSeq || 0) + 1;
    const scroll = $('[data-code-scroll]', box);
    if (scroll && lines()) {
      const L = lines();
      if (S.goto) {
        const g = S.goto.i ?? prettyLine(L, S.goto.line, S.goto.col);
        scroll.scrollTop = Math.max(0, g * LH - scroll.clientHeight / 2);
        S.goto = null;
      }
      renderLines(scroll);
      let raf = 0;
      scroll.addEventListener('scroll', () => {
        if (raf) return;
        raf = requestAnimationFrame(() => {
          raf = 0;
          renderLines(scroll);
        });
      });
      scroll.addEventListener('click', async e => {
        const no = e.target.closest('.no');
        if (!no) return;
        const i = Number(no.closest('.ln').dataset.line);
        toggleBp(...pos(L, i));
      });
      scroll.addEventListener('contextmenu', e => {
        const ln = e.target.closest('.ln');
        if (!ln) return;
        e.preventDefault();
        const i = Number(ln.dataset.line);
        const [o, c] = pos(L, i);
        const has = [...bpsOf(S.file.url).keys()].some(k => bpLine(L, k) === i);
        const sid = S.file.kind === 'js' ? S.file.sid : S.file.kind === 'doc' ? ([...S.scripts.values()].find(s => s.url === S.file.url && s.start <= o && o <= s.end) || {}).sid : null;
        D.menu(
          [
            [has ? 'Remove breakpoint' : 'Add breakpoint', '', () => toggleBp(o, c)],
            ['Add conditional breakpoint…', '', () => askBp(o, c, false)],
            ['Add logpoint…', '', () => askBp(o, c, true)],
            '-',
            ['Continue to here', '', () => S.paused && CDP.try('Debugger.continueToLocation', { location: { scriptId: sid, lineNumber: o, columnNumber: c } }), !S.paused || !sid],
            ['Copy line', '', () => D.copy(L.ls[i], 'Line')],
          ],
          e.clientX,
          e.clientY,
        );
      });
    }
    box.addEventListener('click', async e => {
      const fb = e.target.closest('[data-file]');
      if (fb) {
        const f = files().find(x => x.key === fb.dataset.file);
        if (f) show(f, 0);
        return;
      }
      const fr = e.target.closest('[data-frame]');
      if (fr) {
        S.frame = Number(fr.dataset.frame);
        const c = S.paused.callFrames[S.frame];
        openLoc(c.location, true);
        loadScopes(S.frame);
        return;
      }
      const sc = e.target.closest('[data-scope], [data-sobj]');
      if (sc) {
        const id = sc.dataset.scope || sc.dataset.sobj;
        const map = sc.dataset.scope ? S.scopes : S.open;
        if (map.has(id) && map.get(id) !== 'loading') map.delete(id);
        else {
          map.set(id, 'loading');
          const r = await CDP.try('Runtime.getProperties', { objectId: id, ownProperties: true, generatePreview: true });
          map.set(id, r ? r.result.slice(0, 300) : []);
        }
        return D.paint();
      }
    });
    const exc = $('[data-exc]', box);
    exc.addEventListener('change', async () => {
      S.exc = exc.value;
      store.set('pause-exc', S.exc);
      await CDP.try('Debugger.setPauseOnExceptions', { state: S.exc });
      D.toast(S.exc === 'none' ? 'Exceptions will not pause' : `Will pause on ${S.exc} exceptions`);
    });
    const ev = $('[data-evbp]', box);
    ev.addEventListener('change', async () => {
      const name = ev.value;
      if (!name) return;
      const timer = /^(setTimeout|setInterval|requestAnimationFrame)$/.test(name);
      const on = !S.evbp.has(name);
      const method = timer ? (on ? 'DOMDebugger.setInstrumentationBreakpoint' : 'DOMDebugger.removeInstrumentationBreakpoint') : on ? 'DOMDebugger.setEventListenerBreakpoint' : 'DOMDebugger.removeEventListenerBreakpoint';
      await CDP.try(method, { eventName: name });
      if (on) S.evbp.add(name);
      else S.evbp.delete(name);
      D.toast(on ? `Will pause on ${name}` : `${name} breakpoint removed`);
      D.paint();
    });
    const q = $('[data-keep="srcq"]', box);
    q.addEventListener('input', () => {
      S.q = q.value;
      clearTimeout(S._qt);
      S._qt = setTimeout(() => D.paint(), 120);
    });
    const fq = $('[data-keep="srcfind"]', box);
    if (fq) {
      fq.addEventListener('input', () => {
        S.fq = fq.value;
        clearTimeout(S._ft);
        S._ft = setTimeout(findIn, 160);
      });
      fq.addEventListener('keydown', e => {
        e.stopPropagation();
        if (e.key === 'Enter' && S.fhits.length) {
          e.preventDefault();
          S.fhit = (S.fhit + (e.shiftKey ? -1 : 1) + S.fhits.length) % S.fhits.length;
          S.goto = { i: S.fhits[S.fhit] };
          D.paint();
        }
        if (e.key === 'Escape') {
          S.fq = '';
          S.fhits = [];
          D.paint();
        }
      });
    }
  };
  function findIn() {
    const L = lines();
    S.fhits = [];
    S.fhit = 0;
    if (L && S.fq) {
      const q = S.fq.toLowerCase();
      L.ls.forEach((l, i) => l.toLowerCase().includes(q) && S.fhits.push(i));
      if (S.fhits.length) S.goto = { i: S.fhits[0] };
    }
    D.paint();
  }

  async function toggleBp(line, col, condition) {
    const L = lines();
    if (!L) return;
    const url = S.file.url;
    const map = S.bps.get(url) || new Map();
    const at = prettyLine(L, line, col);
    const k = [...map.keys()].find(x => bpLine(L, x) === at);
    if (k && condition == null) {
      await CDP.try('Debugger.removeBreakpoint', { breakpointId: map.get(k) });
      map.delete(k);
    } else {
      if (k) {
        await CDP.try('Debugger.removeBreakpoint', { breakpointId: map.get(k) });
        map.delete(k);
      }
      const r = await CDP.try('Debugger.setBreakpointByUrl', { url, lineNumber: line, columnNumber: col || undefined, condition: condition || undefined });
      if (!r) return D.toast('Could not set a breakpoint there');
      map.set(line + ':' + col, r.breakpointId);
    }
    S.bps.set(url, map);
    S.paintSeq++;
    const sc = $('[data-code-scroll]', D.dev);
    if (sc) {
      $('.code', sc).dataset.range = '';
      renderLines(sc);
    }
  }
  function askBp(line, col, log) {
    const sc = $('[data-code-scroll]', D.dev);
    const ln = sc && $(`.ln[data-line="${prettyLine(lines(), line, col)}"]`, sc);
    const inp = document.createElement('input');
    inp.className = 'el-edit';
    inp.placeholder = log ? 'Message to log, e.g. "x is", x' : 'Pause only when, e.g. id === 3';
    inp.style.cssText = 'position:absolute;left:60px;right:20px;width:auto;height:22px;z-index:3';
    inp.style.top = (ln ? ln.offsetTop + LH : line * LH) + 'px';
    $('.code', sc).append(inp);
    inp.focus();
    inp.addEventListener('keydown', e => {
      e.stopPropagation();
      if (e.key === 'Enter' && inp.value.trim()) {
        toggleBp(line, col, log ? `console.log(${inp.value}), false` : inp.value);
        inp.remove();
      }
      if (e.key === 'Escape') inp.remove();
    });
    inp.addEventListener('blur', () => inp.remove());
  }

  A.dresume = () => CDP.try('Debugger.resume');
  A.dpause = () => CDP.try('Debugger.pause');
  A.dover = () => CDP.try('Debugger.stepOver');
  A.dinto = () => CDP.try('Debugger.stepInto');
  A.dout = () => CDP.try('Debugger.stepOut');
  A.dactive = async () => {
    S.active = !S.active;
    await CDP.try('Debugger.setBreakpointsActive', { active: S.active });
    D.toast(S.active ? 'Breakpoints on' : 'Breakpoints off');
    D.paint();
  };
  A.dpretty = () => {
    const k = S.file.key;
    if (S.pretty.has(k)) S.pretty.delete(k);
    else S.pretty.add(k);
    D.paint();
  };
  A.dcopysrc = () => D.copy(S.text.get(S.file.key) || '', 'File');
  A.dxhr = () => {
    const r = D.dev.getBoundingClientRect();
    const items = S.xhr.map(x => [`✓ ${x || '(any request)'}`, '', async () => {
      await CDP.try('DOMDebugger.removeXHRBreakpoint', { url: x });
      S.xhr = S.xhr.filter(y => y !== x);
      D.paint();
    }]);
    D.menu([...items, items.length ? '-' : null, ['Pause on any fetch / XHR', '', () => addXhr('')], ['Pause when the URL contains…', '', askXhr]], r.left + 300, r.top + 70);
  };
  function askXhr() {
    const bar = $('.dv-view[data-v="sources"] .dv-tools', D.dev);
    if (!bar) return;
    const inp = document.createElement('input');
    inp.className = 'el-edit';
    inp.placeholder = 'URL contains…';
    inp.style.cssText = 'width:200px;height:24px';
    bar.append(inp);
    inp.focus();
    inp.addEventListener('keydown', e => {
      e.stopPropagation();
      if (e.key === 'Enter' && inp.value.trim()) addXhr(inp.value.trim());
      if (e.key === 'Enter' || e.key === 'Escape') inp.remove();
    });
    inp.addEventListener('blur', () => inp.remove());
  }
  async function addXhr(x) {
    await CDP.try('DOMDebugger.setXHRBreakpoint', { url: x });
    S.xhr.push(x);
    D.toast(x ? `Will pause on requests to *${x}*` : 'Will pause on every fetch / XHR');
    D.paint();
  }
  addEventListener('keydown', e => {
    if (e.key === 'F8') {
      e.preventDefault();
      S.paused ? A.dresume() : A.dpause();
    } else if (e.key === 'F10' && S.paused) {
      e.preventDefault();
      A.dover();
    } else if (e.key === 'F11' && S.paused) {
      e.preventDefault();
      e.shiftKey ? A.dout() : A.dinto();
    }
  });
  D.pausedFrame = () => (S.paused ? S.paused.callFrames[S.frame] : null);
})();
