(() => {
  'use strict';
  const { st, h, lu, $, $$, views: V, acts: A, store } = D;
  const C = { items: [], q: '', lvl: 'all', hist: store.get('hist', []), hpos: -1, draft: '', preserve: store.get('preserve-con', false), depth: 0, open: new Map(), seq: 0 };
  D.C = C;
  const MAX = 1500;

  const kindOf = t => (t === 'error' || t === 'assert' ? 'e' : t === 'warning' || t === 'warn' ? 'w' : t === 'info' ? 'i' : t === 'debug' || t === 'verbose' ? 'i' : 'l');
  function push(item) {
    const last = C.items[C.items.length - 1];
    if (last && last.sig && last.sig === item.sig) {
      last.count = (last.count || 1) + 1;
      return D.soon('console');
    }
    item.id = ++C.seq;
    item.g = C.depth;
    C.items.push(item);
    if (C.items.length > MAX) C.items.splice(0, C.items.length - MAX);
    if (item.k === 'e') C.errors = (C.errors || 0) + 1;
    D.soon('console');
  }
  D.conLine = item => push({ ...item, args: item.args || [{ type: 'string', value: item.t }] });

  const where = f => (f ? { url: f.url, line: f.lineNumber, col: f.columnNumber, sid: f.scriptId } : null);
  CDP.on('Runtime.consoleAPICalled', p => {
    if (/^nisli-(watch-|playing$)/.test(p.args && p.args[0] && p.args[0].value)) return;
    if (p.type === 'clear') {
      C.items = [];
      C.errors = 0;
      return push({ k: 'u', nav: 'Console was cleared by the page', args: [] });
    }
    if (p.type === 'endGroup') {
      C.depth = Math.max(0, C.depth - 1);
      return;
    }
    const top = p.stackTrace && p.stackTrace.callFrames[0];
    const item = { k: kindOf(p.type), type: p.type, args: p.args || [], at: where(top), stack: p.stackTrace };
    item.sig = p.type + '|' + JSON.stringify((p.args || []).map(a => a.value ?? a.description)) + '|' + (top ? top.url + top.lineNumber : '');
    if ((p.args || []).some(a => a.objectId && a.subtype !== 'error')) item.sig = null;
    if (p.type === 'assert' && item.args.length === 0) item.args = [{ type: 'string', value: 'Assertion failed' }];
    push(item);
    if (p.type === 'startGroup' || p.type === 'startGroupCollapsed') C.depth++;
  });
  CDP.on('Runtime.exceptionThrown', p => {
    const x = p.exceptionDetails;
    const obj = x.exception;
    const top = x.stackTrace && x.stackTrace.callFrames[0];
    push({ k: 'e', type: 'exception', args: obj ? [obj] : [{ type: 'string', value: x.text }], prefix: obj && obj.subtype === 'error' ? '' : 'Uncaught ', at: top ? where(top) : x.url ? { url: x.url, line: x.lineNumber, sid: x.scriptId } : null, sig: 'ex|' + (obj ? obj.description : x.text) });
  });
  CDP.on('Log.entryAdded', p => {
    const e = p.entry;
    if (e.source === 'console-api') return;
    push({ k: kindOf(e.level), type: e.source, args: [{ type: 'string', value: e.text }], at: e.url ? { url: e.url, line: e.lineNumber } : null, sig: 'log|' + e.text + '|' + (e.url || ''), tag: e.source });
  });
  CDP.on('Page.frameNavigated', p => {
    if (p.frame.parentId) return;
    C.depth = 0;
    if (!C.preserve) {
      C.items = [];
      C.errors = 0;
      C.open.clear();
      CDP.try('Runtime.releaseObjectGroup', { objectGroup: 'console' });
    }
    push({ k: 'u', nav: 'Navigated to ' + p.frame.url, args: [] });
  });

  D.resets.push(() => {
    C.items = [];
    C.errors = 0;
    C.depth = 0;
    C.open.clear();
  });
  D.inits.push(async () => {
    await Promise.all([CDP.try('Runtime.enable'), CDP.try('Log.enable'), CDP.try('Page.enable')]);
  });

  const trunc = (s, n = 160) => (s.length > n ? s.slice(0, n) + '…' : s);
  function pv(p) {
    if (p.type === 'string') return `<span class="vs">'${h(trunc(p.value, 60))}'</span>`;
    if (p.type === 'number' || p.type === 'bigint') return `<span class="vn">${h(p.value)}</span>`;
    if (p.type === 'boolean') return `<span class="vb">${h(p.value)}</span>`;
    if (p.type === 'undefined' || p.subtype === 'null') return `<span class="vu">${h(p.value || p.type)}</span>`;
    if (p.type === 'function') return '<span class="vf">ƒ</span>';
    if (p.type === 'object' && p.valuePreview) return preview(p.valuePreview, true);
    return `<span>${h(p.value || p.subtype || p.type)}</span>`;
  }
  function preview(pr, inner) {
    if (pr.subtype === 'array' || pr.subtype === 'typedarray') {
      const n = (pr.description.match(/\((\d+)\)/) || [])[1];
      if (inner) return `<span>${h(pr.description)}</span>`;
      return `<span class="vu">(${n || pr.properties.length})</span> [${pr.properties.map(pv).join(', ')}${pr.overflow ? ', …' : ''}]`;
    }
    if (pr.subtype === 'map' || pr.subtype === 'set') {
      const e = (pr.entries || []).map(x => (x.key ? `${preview(x.key, true)} => ` : '') + preview(x.value, true)).join(', ');
      return `<span>${h(pr.description)}</span> {${e}${pr.overflow ? ', …' : ''}}`;
    }
    if (pr.type !== 'object') return pv({ ...pr, value: pr.description });
    if (inner) return `<span>${h(pr.description === 'Object' ? '{…}' : pr.description)}</span>`;
    const head = pr.description && pr.description !== 'Object' ? `<span>${h(pr.description)}</span> ` : '';
    return `${head}{${pr.properties.map(p => `<span class="okey">${h(p.name)}</span>: ${pv(p)}`).join(', ')}${pr.overflow ? ', …' : ''}}`;
  }
  function ro(o, top) {
    if (!o) return '';
    switch (o.type) {
      case 'string':
        return top ? h(o.value) : `<span class="vs">'${h(trunc(o.value, 400))}'</span>`;
      case 'number':
        return `<span class="vn">${h(o.unserializableValue || o.value)}</span>`;
      case 'bigint':
        return `<span class="vn">${h(o.unserializableValue || o.description)}</span>`;
      case 'boolean':
        return `<span class="vb">${o.value}</span>`;
      case 'undefined':
        return '<span class="vu">undefined</span>';
      case 'symbol':
        return `<span class="vs">${h(o.description)}</span>`;
      case 'function':
        return `<span class="vf obj" data-obj="${h(o.objectId)}">ƒ ${h((o.description || '').split('\n')[0].replace(/^function\s*/, '').slice(0, 80))}</span>`;
      case 'object': {
        if (o.subtype === 'null') return '<span class="vu">null</span>';
        if (o.subtype === 'node') return `<span class="vnode" data-node="${h(o.objectId)}">${h(o.description)}</span>`;
        if (o.subtype === 'error') return `<span class="obj" data-obj="${h(o.objectId)}">${h(o.description || 'Error')}</span>`;
        if (o.subtype === 'regexp' || o.subtype === 'date') return `<span class="vs">${h(o.description)}</span>`;
        const body = o.preview ? preview(o.preview, false) : h(o.description || 'Object');
        return `<span class="obj" data-obj="${h(o.objectId)}">${body}</span>`;
      }
    }
    return h(o.description || o.value);
  }
  function fmt(args) {
    if (!args.length) return '';
    const first = args[0];
    if (first.type !== 'string' || !/%[sdifoOc]/.test(first.value)) return args.map((a, i) => ro(a, i === 0 || a.type === 'string')).join(' ');
    let i = 1;
    let out = '';
    let style = '';
    const parts = first.value.split(/(%[sdifoOc])/);
    parts.forEach(p => {
      if (!/^%[sdifoOc]$/.test(p)) return (out += style ? `<span style="${h(style)}">${h(p)}</span>` : h(p));
      const a = args[i++];
      if (!a) return (out += h(p));
      if (p === '%c') {
        const s = document.createElement('span').style;
        s.cssText = String(a.value);
        style = [...s].filter(k => /^(color|background-color|font-|text-|padding|margin|border|line-height|letter-spacing)/.test(k) && !/url\(|image-set\(/i.test(s.getPropertyValue(k))).map(k => `${k}:${s.getPropertyValue(k)}`).join(';');
        return;
      }
      if (p === '%s') out += a.type === 'string' ? h(a.value) : ro(a);
      else if (p === '%d' || p === '%i') out += `<span class="vn">${h(Math.trunc(Number(a.value)))}</span>`;
      else if (p === '%f') out += `<span class="vn">${h(Number(a.value))}</span>`;
      else out += ro(a);
    });
    return out + args.slice(i).map(a => ' ' + ro(a, a.type === 'string')).join('');
  }
  function treeHTML(objectId) {
    const props = C.open.get(objectId);
    if (!props) return '';
    if (props === 'loading') return '<div class="tree"><div class="vu">…</div></div>';
    return `<div class="tree">${props
      .map(p => `<div><span class="okey${p.enumerable === false ? ' dim' : ''}">${h(p.name)}</span>: ${p.value ? ro(p.value) : p.get ? '<span class="vu">(…)</span>' : '<span class="vu">undefined</span>'}${p.value && p.value.objectId ? treeHTML(p.value.objectId) : ''}</div>`)
      .join('')}</div>`;
  }
  const srcText = a => (a && a.url ? `${(a.url.split('?')[0].split('/').pop() || '(index)').slice(0, 40)}:${(a.line || 0) + 1}` : '');
  function row(it) {
    if (it.nav) return `<div class="u" data-ci="${it.id}"><span class="msg nav">${h(it.nav)}</span></div>`;
    const ico = it.k === 'e' ? lu('circle-alert') : it.k === 'w' ? lu('triangle-alert') : it.k === 'u' ? lu('chevron-right') : it.k === 'r' ? lu('arrow-left') : '<span style="width:13px;flex:none"></span>';
    const objs = it.args.filter(a => a.objectId && C.open.has(a.objectId));
    const grp = it.type === 'startGroup' || it.type === 'startGroupCollapsed';
    return `<div class="${it.k}${it.g ? ' g' : ''}" data-ci="${it.id}" style="--g:${it.g || 0}">${ico}<span class="msg">${it.count ? `<span class="cnt">${it.count}</span>` : ''}${it.prefix ? h(it.prefix) : ''}${grp ? '<span class="grp">' : ''}${fmt(it.args)}${grp ? '</span>' : ''}${objs.map(a => treeHTML(a.objectId)).join('')}</span>${it.at && it.at.url ? `<span class="srcl" data-src="${it.id}" title="${h(it.at.url)}">${h(srcText(it.at))}</span>` : ''}</div>`;
  }

  V.console = box => {
    const q = C.q.toLowerCase();
    const lv = C.lvl;
    const shown = C.items.filter(it => (lv === 'all' || it.k === lv || (lv === 'l' && (it.k === 'l' || it.k === 'i')) || it.nav || it.k === 'u' || it.k === 'r') && (!q || (it.nav || '') .toLowerCase().includes(q) || it.args.some(a => String(a.value ?? a.description ?? '').toLowerCase().includes(q))));
    const counts = { e: C.items.filter(i => i.k === 'e').length, w: C.items.filter(i => i.k === 'w').length };
    box.innerHTML = `<div class="dv-tools"><div class="dv-find">${lu('search')}<input data-keep="conq" data-find type="text" placeholder="Filter" value="${h(C.q)}" spellcheck="false"></div><div class="dv-chips">${[['all', 'All'], ['l', 'Logs'], ['w', `Warnings${counts.w ? ' ' + counts.w : ''}`], ['e', `Errors${counts.e ? ' ' + counts.e : ''}`]].map(([k, l]) => `<button class="dv-chip${C.lvl === k ? ' on' : ''}" data-cl="${k}">${l}</button>`).join('')}</div><label class="lbl-tog" title="Keep messages when the page navigates"><input type="checkbox" data-conpres${C.preserve ? ' checked' : ''}>Preserve</label><button class="dv-b" type="button" data-dv="conclear" title="Clear   Ctrl L">${lu('trash')}</button></div><div class="dv-con" data-con>${shown.map(row).join('')}</div><div class="dv-prompt">${lu('chevron-right')}<textarea data-keep="coninput" rows="1" placeholder="Run JavaScript in the page   ↑ history   Shift Enter new line" spellcheck="false">${h(C.draft)}</textarea></div>`;
  };
  D.after.console = box => {
    const con = $('[data-con]', box);
    const inp = $('[data-keep="coninput"]', box);
    const fit = () => {
      inp.style.height = '22px';
      inp.style.height = Math.min(120, inp.scrollHeight) + 'px';
    };
    fit();
    if (C.stick !== false) con.scrollTop = con.scrollHeight;
    con.addEventListener('scroll', () => (C.stick = con.scrollTop + con.clientHeight >= con.scrollHeight - 8));
    inp.addEventListener('input', () => {
      C.draft = inp.value;
      fit();
    });
    inp.addEventListener('keydown', e => {
      e.stopPropagation();
      if (e.key === 'Enter' && !e.shiftKey) {
        e.preventDefault();
        const v = inp.value.trim();
        if (!v) return;
        run(v);
        inp.value = '';
        C.draft = '';
        return;
      }
      if (e.key === 'l' && e.ctrlKey) {
        e.preventDefault();
        return A.conclear();
      }
      const multi = inp.value.includes('\n');
      if (e.key === 'ArrowUp' && (!multi || inp.selectionStart === 0) && C.hist.length) {
        e.preventDefault();
        if (C.hpos < 0) C.saved = inp.value;
        C.hpos = Math.min(C.hist.length - 1, C.hpos + 1);
        inp.value = C.hist[C.hist.length - 1 - C.hpos];
        fit();
      }
      if (e.key === 'ArrowDown' && C.hpos >= 0 && (!multi || inp.selectionStart === inp.value.length)) {
        e.preventDefault();
        C.hpos--;
        inp.value = C.hpos < 0 ? C.saved || '' : C.hist[C.hist.length - 1 - C.hpos];
        fit();
      }
    });
    con.addEventListener('click', async e => {
      const sel = String(getSelection());
      const ob = !sel && e.target.closest('[data-obj]');
      if (ob) {
        const id = ob.dataset.obj;
        if (C.open.has(id)) C.open.delete(id);
        else {
          C.open.set(id, 'loading');
          D.paint();
          const r = await CDP.try('Runtime.getProperties', { objectId: id, ownProperties: true, generatePreview: true });
          const list = r ? [...(r.result || []), ...(r.internalProperties || []).map(p => ({ ...p, name: `[[${p.name}]]` }))] : [];
          C.open.set(id, list.filter(p => p.name !== '__proto__' || list.length < 3).slice(0, 300));
        }
        C.stick = false;
        return D.paint();
      }
      const nd = !sel && e.target.closest('[data-node]');
      if (nd) {
        const r = await CDP.try('DOM.requestNode', { objectId: nd.dataset.node });
        if (r && r.nodeId && D.selectNode) D.selectNode(r.nodeId);
        return;
      }
      const s = e.target.closest('[data-src]');
      if (s) {
        const it = C.items.find(x => x.id === Number(s.dataset.src));
        if (it && it.at) {
          if (it.at.sid && D.openScript) D.openScript(it.at.sid, it.at.line);
          else if (D.openUrl) D.openUrl(it.at.url, it.at.line);
        }
      }
    });
    con.addEventListener('pointerover', e => {
      const nd = e.target.closest('[data-node]');
      if (nd) CDP.try('Overlay.highlightNode', { objectId: nd.dataset.node, highlightConfig: { contentColor: { r: 111, g: 168, b: 220, a: 0.66 }, showInfo: true } });
    });
    con.addEventListener('pointerout', e => {
      if (e.target.closest('[data-node]')) CDP.try('Overlay.hideHighlight');
    });
    box.addEventListener('click', e => {
      const cl = e.target.closest('[data-cl]');
      if (cl) {
        C.lvl = cl.dataset.cl;
        D.paint();
      }
      const pr = e.target.closest('[data-conpres]');
      if (pr) {
        C.preserve = pr.checked;
        store.set('preserve-con', C.preserve);
      }
    });
    const q = $('[data-keep="conq"]', box);
    q.addEventListener('input', () => {
      C.q = q.value;
      clearTimeout(C._qt);
      C._qt = setTimeout(() => D.paint(), 120);
    });
  };
  async function run(v) {
    C.hist = C.hist.filter(x => x !== v).concat(v).slice(-100);
    store.set('hist', C.hist);
    C.hpos = -1;
    C.stick = true;
    push({ k: 'u', args: [{ type: 'string', value: v }], code: true });
    const frame = D.pausedFrame && D.pausedFrame();
    const r = frame
      ? await CDP.try('Debugger.evaluateOnCallFrame', { callFrameId: frame.callFrameId, expression: v, includeCommandLineAPI: true, generatePreview: true, objectGroup: 'console' })
      : await CDP.try('Runtime.evaluate', { expression: v, includeCommandLineAPI: true, replMode: true, generatePreview: true, userGesture: true, awaitPromise: /\bawait\b/.test(v), objectGroup: 'console' });
    if (!r) return push({ k: 'e', args: [{ type: 'string', value: 'Could not run that in the page.' }] });
    if (r.exceptionDetails) {
      const x = r.exceptionDetails;
      return push({ k: 'e', prefix: 'Uncaught ', args: [x.exception || { type: 'string', value: x.text }] });
    }
    push({ k: 'r', args: [r.result] });
  }
  D.conRun = run;
  A.conclear = () => {
    C.items = [];
    C.errors = 0;
    C.open.clear();
    CDP.try('Runtime.discardConsoleEntries');
    CDP.try('Runtime.releaseObjectGroup', { objectGroup: 'console' });
    D.paint();
  };
  const prevBadge = D.badge;
  D.badge = id => (id === 'console' ? C.items.filter(i => i.k === 'e').length : prevBadge ? prevBadge(id) : 0);
})();
