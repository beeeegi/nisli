(() => {
  'use strict';
  const D = window.NisliDev;
  if (!D) return;
  const { h, lu, kb, $, $$, st, HOST, JARS, ORDERS, PRODUCTS, clone, token, jarOf, netOf, isDemo, api, fire, grade } = D;
  const V = D.views;
  const A = D.acts;
  const sev = s => `<span class="sev ${s}">${s === 'h' ? 'High' : s === 'm' ? 'Med' : s === 'l' ? 'Low' : 'Info'}</span>`;
  const when = t => {
    const s = Math.round((Date.now() - t) / 1000);
    return s < 60 ? s + 's ago' : Math.round(s / 60) + 'm ago';
  };

  const SHOP_CSS = [
    '.shop { min-height: 100%; background: #fbfaf7; color: #1f2328; font: 14px/1.5 system-ui, sans-serif; }',
    '.shop header.s-top { display: flex; align-items: center; gap: 22px; height: 58px; padding: 0 26px; background: #fff; border-bottom: 1px solid #ebe7df; }',
    '.shop .s-logo { font-weight: 800; font-size: 18px; letter-spacing: -.02em; color: #c2410c; }',
    '.shop nav { display: flex; gap: 16px; font-size: 13.5px; color: #57606a; }',
    '.shop nav a { color: inherit; cursor: pointer; }',
    '.shop .s-search { flex: 1; display: flex; max-width: 360px; margin-left: auto; }',
    '.shop .s-search input { flex: 1; height: 34px; padding: 0 12px; border: 1px solid #d8d3c8; border-radius: 8px 0 0 8px; outline: 0; font: inherit; background: #fff; color: #1f2328; }',
    '.shop .s-search button { height: 34px; padding: 0 14px; border-radius: 0 8px 8px 0; background: #1f2328; color: #fff; font-weight: 600; }',
    '.shop .s-user { font-size: 13px; color: #57606a; }',
    '.shop .s-hero { margin: 22px 26px 0; padding: 26px 28px; border-radius: 14px; background: linear-gradient(120deg, #fde7d3, #fbd5b5); }',
    '.shop .s-hero h1 { font-size: 26px; letter-spacing: -.02em; }',
    '.shop .s-hero p { margin-top: 4px; color: #6b4b32; }',
    '.shop .s-res { margin: 18px 26px 0; color: #57606a; font-size: 13px; }',
    '.shop .s-grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(170px, 1fr)); gap: 16px; padding: 14px 26px 26px; }',
    '.shop .s-card { padding: 12px; border-radius: 12px; background: #fff; border: 1px solid #ebe7df; }',
    '.shop .s-img { height: 110px; border-radius: 8px; background: linear-gradient(135deg, hsl(var(--h) 60% 86%), hsl(var(--h) 50% 72%)); }',
    '.shop .s-card h3 { margin-top: 10px; font-size: 14px; }',
    '.shop .s-card .s-price { margin-top: 2px; font-weight: 700; color: #c2410c; }',
    '.shop .s-card button { margin-top: 10px; width: 100%; height: 32px; border-radius: 8px; background: #1f2328; color: #fff; font-weight: 600; font-size: 13px; }',
    '.shop .s-card button:hover { background: #c2410c; }',
    '.shop .s-login { margin: 0 26px 30px; padding: 18px; border-radius: 12px; background: #fff; border: 1px solid #ebe7df; display: grid; grid-template-columns: 1fr 1fr auto; gap: 10px; align-items: end; }',
    '.shop .s-login h2 { grid-column: 1 / -1; font-size: 15px; }',
    '.shop .s-login label { display: grid; gap: 4px; font-size: 12px; color: #57606a; }',
    '.shop .s-login input { height: 34px; padding: 0 10px; border: 1px solid #d8d3c8; border-radius: 8px; font: inherit; color: #1f2328; background: #fff; }',
    '.shop .s-login button { height: 34px; padding: 0 16px; border-radius: 8px; background: #c2410c; color: #fff; font-weight: 600; }',
    '.shop .s-foot { padding: 18px 26px; border-top: 1px solid #ebe7df; font-size: 12px; color: #8b949e; }',
    '.shop .s-demo { display: inline-block; margin-left: 8px; padding: 1px 7px; border-radius: 6px; background: #1f2328; color: #fff; font-size: 10.5px; font-weight: 700; letter-spacing: .04em; }',
    '.shop .s-hidden { display: none; }',
  ];
  const sheetEl = document.createElement('style');
  sheetEl.id = 'acme-css';
  sheetEl.dataset.file = 'assets/shop.css';
  sheetEl.textContent = SHOP_CSS.join('\n');
  document.head.append(sheetEl);

  const VOID = new Set(['area', 'base', 'br', 'col', 'embed', 'hr', 'img', 'input', 'link', 'meta', 'source', 'track', 'wbr']);
  const INHERIT = /^(color|cursor|direction|font|letter-spacing|line-height|list-style|quotes|tab-size|text-align|text-indent|text-shadow|text-transform|visibility|white-space|word-spacing|word-break|overflow-wrap)/;
  const TREE = { expanded: new Set(), side: 'styles', find: '', hits: [], hit: 0, undo: [], off: new Map(), cls: false, sf: '', cf: '', all: false, shown: null };
  D.resetTree = () => {
    TREE.expanded.clear();
    TREE.hits = [];
    TREE.undo = [];
  };
  const root = () => D.pageRoot();
  function pathOf(n) {
    const r = root();
    const parts = [];
    while (n && n !== r && n.parentNode) {
      parts.unshift([...n.parentNode.children].indexOf(n));
      n = n.parentNode;
    }
    return parts.join('.');
  }
  function nodeAt(path) {
    let n = root();
    if (path == null) return null;
    if (path === '') return n;
    for (const i of path.split('.')) n = n && n.children[Number(i)];
    return n || null;
  }
  const selNode = () => (st.sel.path != null ? nodeAt(st.sel.path) : null);
  function reveal(n) {
    const r = root();
    for (let p = n.parentNode; p; p = p.parentNode) {
      TREE.expanded.add(pathOf(p));
      if (p === r) break;
    }
  }
  D.selectNode = n => {
    reveal(n);
    st.sel.path = pathOf(n);
    D.repaint();
    const t = $('[data-tree]', D.dev);
    if (t) t.focus({ preventScroll: true });
  };

  function flags(n) {
    const out = [];
    const tag = n.tagName.toLowerCase();
    const inl = [...n.attributes].filter(a => /^on/i.test(a.name)).map(a => a.name);
    if (inl.length) out.push(['inline handler', `${inl.join(', ')} runs inline script, which a strict CSP blocks`]);
    if (tag === 'input' && n.type === 'hidden' && n.value) out.push(['hidden field', `name="${n.name}" is sent with the form. Anyone can change it, so the server must not trust it`]);
    if (tag === 'input' && n.type === 'password' && n.getAttribute('autocomplete') === 'off') out.push(['autocomplete=off', 'Stops password managers from filling this field']);
    if (tag === 'a' && n.target === '_blank' && !/noopener|noreferrer/.test(n.rel)) out.push(['no noopener', 'The opened page can reach back through window.opener']);
    if (/^\s*javascript:/i.test(n.getAttribute('href') || '')) out.push(['javascript: url', 'Script inside a link']);
    if (tag === 'iframe') out.push(['iframe', n.getAttribute('sandbox') == null ? 'Not sandboxed' : 'Sandboxed']);
    if (tag === 'form' && (n.method || '').toLowerCase() === 'post' && !n.querySelector('input[name*="csrf" i]')) out.push(['no csrf field', 'POST form without an anti-CSRF token']);
    return out;
  }
  function attrHTML(a) {
    const v = a.value;
    const short = v.length > 64 ? v.slice(0, 64) + '…' : v;
    const warn = /^on/i.test(a.name) ? ' warn' : '';
    const link = /^(href|src|action|formaction|srcset)$/.test(a.name) ? ' link' : '';
    return ` <span class="ea${warn}" data-ea="${h(a.name)}">${h(a.name)}</span>${v || a.name === 'value' ? `<span class="et">=</span><span class="ev${link}${warn}" data-ea="${h(a.name)}">"${h(short)}"</span>` : ''}`;
  }
  const openTag = n => `<span class="et">&lt;<span class="en">${n.tagName.toLowerCase()}</span></span>${[...n.attributes].map(attrHTML).join('')}<span class="et">&gt;</span>`;
  const closeTag = n => `<span class="et">&lt;/<span class="en">${n.tagName.toLowerCase()}</span>&gt;</span>`;
  const textOf = n => n.textContent.replace(/\s+/g, ' ').trim();
  function rowsOf(n, d, out) {
    const path = pathOf(n);
    const name = n.tagName.toLowerCase();
    const kids = [...n.childNodes].filter(c => c.nodeType === 1 || (c.nodeType === 3 && c.textContent.trim()) || c.nodeType === 8);
    const onlyText = !kids.some(c => c.nodeType === 1) && kids.length === 1 && kids[0].nodeType === 3 && textOf(kids[0]).length <= 80;
    const leaf = !kids.length || onlyText || VOID.has(name);
    const open = !leaf && TREE.expanded.has(path);
    const sel = st.sel.path === path;
    const gone = n.classList.contains('nisli-hide') || getComputedStyle(n).display === 'none';
    const hit = TREE.hits[TREE.hit] === path ? ' hit' : TREE.hits.includes(path) ? ' match' : '';
    let body = openTag(n);
    if (onlyText) body += `<span class="ex">${h(textOf(kids[0]))}</span>${closeTag(n)}`;
    else if (!VOID.has(name) && !kids.length) body += closeTag(n);
    else if (!VOID.has(name) && !open) body += `<span class="ell">…</span>${closeTag(n)}`;
    out.push(`<div class="el-row${open ? ' open' : ''}${sel ? ' sel' : ''}${gone ? ' gone' : ''}${hit}" data-path="${path}" style="--d:${d}"><span class="tw${leaf ? ' leaf' : ''}">${lu('chevron-right')}</span><span class="txt">${body}</span>${flags(n).map(f => `<span class="el-flag" title="${h(f[1])}">${h(f[0])}</span>`).join('')}${sel ? '<span class="eq">== $0</span>' : ''}</div>`);
    if (!open) return;
    kids.forEach(c => {
      if (c.nodeType === 1) rowsOf(c, d + 1, out);
      else if (c.nodeType === 3) out.push(`<div class="el-row tx" data-text="${path}|${[...n.childNodes].indexOf(c)}" style="--d:${d + 1}"><span class="tw leaf"></span><span class="txt"><span class="ex">"${h(textOf(c))}"</span></span></div>`);
      else out.push(`<div class="el-row tx" style="--d:${d + 1}"><span class="tw leaf"></span><span class="txt"><span class="ec">&lt;!--${h(c.textContent.trim().slice(0, 80))}--&gt;</span></span></div>`);
    });
    out.push(`<div class="el-row end" data-close="${path}" style="--d:${d}"><span class="tw leaf"></span><span class="txt">${closeTag(n)}</span></div>`);
  }

  const crumbLabel = n => `<span class="en">${n.tagName.toLowerCase()}</span>${n.id ? `<span class="ci">#${h(n.id)}</span>` : ''}${[...n.classList].filter(c => c !== 'nisli-hide').slice(0, 2).map(c => `<span class="cc">.${h(c)}</span>`).join('')}`;
  function crumbs(n) {
    const r = root();
    const list = [];
    for (let p = n; p; p = p.parentNode) {
      list.unshift(p);
      if (p === r) break;
    }
    return `<div class="el-crumbs">${list.map(p => `<button type="button" data-crumb="${pathOf(p)}"${p === n ? ' class="on"' : ''}>${crumbLabel(p)}</button>`).join('<i>›</i>')}</div>`;
  }

  function specOf(sel) {
    const s = sel.replace(/::?[a-z-]+\([^)]*\)/gi, m => (/^:(not|is|has)/i.test(m) ? m.slice(m.indexOf('(') + 1, -1) : ':x'));
    const a = (s.match(/#[\w-]+/g) || []).length;
    const b = (s.match(/\.[\w-]+|\[[^\]]+\]|:(?!:)[\w-]+/g) || []).length;
    const c = (s.replace(/#[\w-]+|\.[\w-]+|\[[^\]]+\]|:+[\w-]+/g, ' ').match(/[a-z][\w-]*/gi) || []).length;
    return [a, b, c];
  }
  const cmpSpec = (x, y) => x[0] - y[0] || x[1] - y[1] || x[2] - y[2];
  function siteRules() {
    const out = [];
    [...document.styleSheets].forEach(sh => {
      const own = sh.ownerNode;
      if (!own || !own.dataset || !own.dataset.file) return;
      let rules;
      try {
        rules = sh.cssRules;
      } catch {
        return;
      }
      [...rules].forEach((rule, i) => rule.selectorText && out.push({ rule, file: own.dataset.file, line: i + 1, order: out.length }));
    });
    return out;
  }
  const STATE = /:(hover|focus|focus-visible|focus-within|active|visited)\b/;
  function matchRule(n, r) {
    const parts = r.rule.selectorText.split(',').map(s => s.trim());
    const hits = [];
    parts.forEach(p => {
      try {
        if (n.matches(p)) hits.push({ p, spec: specOf(p) });
        else if (STATE.test(p) && n.matches(p.replace(new RegExp(STATE.source, 'g'), ''))) hits.push({ p, spec: specOf(p), state: p.match(STATE)[0] });
      } catch {}
    });
    if (!hits.length) return null;
    const live = hits.filter(x => !x.state);
    const pool = live.length ? live : hits;
    const best = pool.reduce((a, b) => (cmpSpec(b.spec, a.spec) > 0 ? b : a));
    return { ...r, parts, hits: hits.map(x => x.p), spec: best.spec, state: live.length ? '' : best.state };
  }
  const SHORT = ['margin', 'padding', 'border-radius', 'border', 'border-top', 'border-bottom', 'border-left', 'border-right', 'font', 'background', 'gap', 'inset', 'flex', 'grid-column', 'grid-row', 'overflow', 'outline', 'transition', 'animation', 'place-items', 'list-style', 'text-decoration'];
  const LONG = {
    gap: x => x === 'row-gap' || x === 'column-gap',
    inset: x => ['top', 'right', 'bottom', 'left'].includes(x),
    flex: x => ['flex-grow', 'flex-shrink', 'flex-basis'].includes(x),
    'place-items': x => x === 'align-items' || x === 'justify-items',
    font: x => x.startsWith('font-') || x === 'line-height',
    border: x => /^border-(top|right|bottom|left)-(width|style|color)$|^border-image-/.test(x),
    'border-radius': x => /^border-(top|bottom)-(left|right)-radius$/.test(x),
    'border-top': x => /^border-top-(width|style|color)$/.test(x),
    'border-bottom': x => /^border-bottom-(width|style|color)$/.test(x),
    'border-left': x => /^border-left-(width|style|color)$/.test(x),
    'border-right': x => /^border-right-(width|style|color)$/.test(x),
    'grid-column': x => x === 'grid-column-start' || x === 'grid-column-end',
    'grid-row': x => x === 'grid-row-start' || x === 'grid-row-end',
  };
  function declsOf(style) {
    const list = [];
    for (let i = 0; i < style.length; i++) list.push({ name: style[i], value: style.getPropertyValue(style[i]), imp: style.getPropertyPriority(style[i]) === 'important' });
    const used = new Set();
    const out = [];
    SHORT.forEach(s => {
      const v = style.getPropertyValue(s);
      if (!v) return;
      const own = LONG[s] || (x => x.startsWith(s + '-'));
      const longs = list.filter(d => !used.has(d.name) && (d.name === s || own(d.name)));
      if (!longs.length) return;
      longs.forEach(d => used.add(d.name));
      out.push({ name: s, value: v, imp: style.getPropertyPriority(s) === 'important', longs: longs.map(d => d.name) });
    });
    list.forEach(d => !used.has(d.name) && out.push(d));
    const order = list.map(d => d.name);
    return out.sort((a, b) => order.indexOf(a.longs ? a.longs[0] : a.name) - order.indexOf(b.longs ? b.longs[0] : b.name));
  }
  const keyOf = (b, name) => (b.kind === 'inline' ? 'inline:' + pathOf(b.node) : b.r.file + ':' + b.r.line) + '|' + name;
  function withOff(b) {
    const pre = keyOf(b, '');
    for (const [k, v] of TREE.off) {
      if (!k.startsWith(pre)) continue;
      const name = k.slice(pre.length);
      if (!b.decls.some(d => d.name === name)) b.decls.push({ name, value: v });
    }
    b.decls.forEach(d => (d.off = TREE.off.has(keyOf(b, d.name))));
    return b;
  }
  function blocksFor(n, onlyInherit) {
    const pick = ds => (onlyInherit ? ds.filter(d => INHERIT.test(d.name)) : ds);
    const rules = siteRules()
      .map(r => matchRule(n, r))
      .filter(r => r && !(onlyInherit && r.state))
      .sort((a, b) => cmpSpec(b.spec, a.spec) || b.order - a.order);
    const list = [withOff({ kind: 'inline', node: n, label: onlyInherit ? 'style attribute' : 'element.style', decls: declsOf(n.style), style: n.style })];
    rules.forEach(r => list.push(withOff({ kind: 'rule', node: n, r, label: r.rule.selectorText, decls: declsOf(r.rule.style), style: r.rule.style, state: r.state })));
    list.forEach(b => (b.decls = pick(b.decls)));
    return list;
  }
  function cascade(n) {
    const won = new Map();
    const mark = b =>
      b.decls.forEach(d => {
        if (d.off || b.state) return;
        const names = d.longs || [d.name];
        const beaten = names.every(x => won.has(x) && !(d.imp && !won.get(x).imp));
        d.dead = beaten;
        if (!beaten) names.forEach(x => (!won.has(x) || (d.imp && !won.get(x).imp)) && won.set(x, { imp: d.imp, from: b }));
      });
    const blocks = blocksFor(n, false);
    blocks.forEach(mark);
    const inherited = [];
    const r = root();
    if (n !== r) {
      for (let p = n.parentNode; p; p = p.parentNode) {
        const keep = blocksFor(p, true).filter(b => b.decls.length);
        keep.forEach(mark);
        if (keep.length) inherited.push({ node: p, blocks: keep });
        if (p === r) break;
      }
    }
    return { blocks, inherited, won };
  }
  function valueHTML(v) {
    v = v.replace(/rgb\((\d+),\s*(\d+),\s*(\d+)\)/g, (m, r, g, b) => '#' + [r, g, b].map(x => Number(x).toString(16).padStart(2, '0')).join(''));
    const num = s =>
      s
        .split(/(-?\d*\.?\d+(?:px|em|rem|%|s|ms|deg|fr|vh|vw)?)/)
        .map((x, i) => (i % 2 ? `<span class="nm">${h(x)}</span>` : h(x)))
        .join('');
    const re = /#[0-9a-f]{3,8}\b|rgba?\([^)]*\)|hsla?\([^)]*\)/gi;
    let out = '';
    let last = 0;
    let m;
    while ((m = re.exec(v))) {
      out += num(v.slice(last, m.index)) + `<i class="csw" style="--c:${h(m[0])}"></i>${h(m[0])}`;
      last = m.index + m[0].length;
    }
    return out + num(v.slice(last));
  }
  const selHTML = b => (b.kind === 'inline' ? `<span class="sl">${b.label}</span>` : b.r.parts.map(p => `<span class="${b.r.hits.includes(p) ? 'sl' : 'sl miss'}">${h(p)}</span>`).join('<span class="sl miss">, </span>'));
  function blockHTML(b, bi, group) {
    const f = TREE.sf.toLowerCase();
    const decls = b.decls.filter(d => !f || d.name.includes(f) || d.value.toLowerCase().includes(f));
    if (f && !decls.length) return '';
    if (group !== 'own' && !decls.length) return '';
    const src = b.kind === 'inline' ? '' : `<button type="button" class="src" data-elsrc="${b.r.file}:${b.r.line}">${h(b.r.file.split('/').pop())}:${b.r.line}</button>`;
    return `<section class="el-rule${b.state ? ' state' : ''}" data-block="${group}:${bi}"><header><span class="sel">${selHTML(b)}<span class="br"> {</span></span>${b.state ? `<span class="pill">${b.state}</span>` : ''}${src}</header>${decls
      .map(d => `<div class="dc${d.dead ? ' dead' : ''}${d.off ? ' off' : ''}"><input type="checkbox" class="ck" data-elck="${group}:${bi}|${h(d.name)}"${d.off ? '' : ' checked'} title="Turn this declaration ${d.off ? 'on' : 'off'}"><span class="pn">${h(d.name)}</span><span class="pc">: </span><span class="pv" data-elval="${group}:${bi}|${h(d.name)}" title="Click to edit. Arrow keys nudge numbers">${valueHTML(d.value)}${d.imp ? ' <b class="imp">!important</b>' : ''}</span><span class="pc">;</span></div>`)
      .join('')}<footer>}</footer></section>`;
  }
  let CAS = null;
  function stylesPane(n) {
    CAS = cascade(n);
    const own = CAS.blocks.map((b, i) => blockHTML(b, i, 'own')).join('');
    const inh = CAS.inherited
      .map((g, gi) => {
        const html = g.blocks.map((b, i) => blockHTML(b, i, 'inh' + gi)).join('');
        return html ? `<div class="el-inh">Inherited from <button type="button" data-crumb="${pathOf(g.node)}">${crumbLabel(g.node)}</button></div>${html}` : '';
      })
      .join('');
    const offCls = (n.dataset.offcls || '').split(' ').filter(Boolean);
    const cls = TREE.cls ? `<div class="el-cls">${[...n.classList].filter(c => c !== 'nisli-hide').map(c => `<label><input type="checkbox" checked data-elcls="${h(c)}">.${h(c)}</label>`).join('')}${offCls.map(c => `<label class="off"><input type="checkbox" data-elcls="${h(c)}">.${h(c)}</label>`).join('')}<input class="dv-in" data-keep="elnewcls" placeholder="Add class, Enter" spellcheck="false"></div>` : '';
    return `<div class="el-bar"><input class="dv-in" data-keep="elsf" placeholder="Filter styles" value="${h(TREE.sf)}" spellcheck="false"><button type="button" class="dv-b${TREE.cls ? ' on' : ''}" data-dv="elcls" title="Turn classes on and off">.cls</button><button type="button" class="dv-b" data-dv="eladd" title="Add an inline style">${lu('plus')}</button></div>${cls}<div class="el-rules">${own}${inh}</div>`;
  }
  const COMMON = ['display', 'position', 'box-sizing', 'width', 'height', 'margin-top', 'margin-right', 'margin-bottom', 'margin-left', 'padding-top', 'padding-right', 'padding-bottom', 'padding-left', 'border-top-width', 'border-top-left-radius', 'color', 'background-color', 'background-image', 'font-family', 'font-size', 'font-weight', 'line-height', 'letter-spacing', 'text-align', 'opacity', 'z-index', 'overflow-x', 'overflow-y', 'flex-direction', 'justify-content', 'align-items', 'gap', 'grid-template-columns', 'cursor', 'visibility', 'transform', 'pointer-events'];
  function computedPane(n) {
    const cs = getComputedStyle(n);
    const f = TREE.cf.toLowerCase();
    const names = TREE.all || f ? [...cs].filter(p => !p.startsWith('--')).sort() : COMMON;
    const cas = CAS || cascade(n);
    const winner = p => cas.won.get(p) || cas.won.get(SHORT.find(s => p.startsWith(s + '-')) || '');
    const rows = names
      .filter(p => !f || p.includes(f) || cs.getPropertyValue(p).toLowerCase().includes(f))
      .map(p => {
        const w = winner(p);
        const src = w ? (w.from.kind === 'rule' ? `<button type="button" class="src" data-elsrc="${w.from.r.file}:${w.from.r.line}" title="${h(w.from.label)}">${h(w.from.label.length > 26 ? '…' + w.from.label.slice(-25) : w.from.label)}</button>` : '<span class="src">element.style</span>') : '';
        return `<div class="cp${w ? ' set' : ''}"><span class="pn">${p}</span><span class="pv">${valueHTML(cs.getPropertyValue(p))}</span>${src}</div>`;
      })
      .join('');
    return `<div class="el-bar"><input class="dv-in" data-keep="elcf" placeholder="Filter properties" value="${h(TREE.cf)}" spellcheck="false"><label class="el-tog"><input type="checkbox" data-dv="elall"${TREE.all ? ' checked' : ''}>All</label></div><div class="el-comp">${rows || '<div class="empty">No matching properties.</div>'}</div>`;
  }
  function layoutPane(n) {
    const cs = getComputedStyle(n);
    const r = n.getBoundingClientRect();
    const num = p => parseFloat(cs.getPropertyValue(p)) || 0;
    const px = p => (num(p) ? +num(p).toFixed(1) : '–');
    const side = (k, suf = '') => ['top', 'right', 'bottom', 'left'].map(s => px(`${k}-${s}${suf}`));
    const cw = r.width - num('padding-left') - num('padding-right') - num('border-left-width') - num('border-right-width');
    const ch = r.height - num('padding-top') - num('padding-bottom') - num('border-top-width') - num('border-bottom-width');
    const ring = (cls, label, v, inner) => `<div class="bx ${cls}"><small>${label}</small><span class="t">${v[0]}</span><span class="r">${v[1]}</span><span class="b">${v[2]}</span><span class="l">${v[3]}</span>${inner}</div>`;
    const kv = list => list.filter(([, v]) => v && !['normal', 'none', 'auto', '0px', 'static', 'visible', 'nowrap', 'row'].includes(v)).map(([k, v]) => `<div class="cp"><span class="pn">${k}</span><span class="pv">${valueHTML(v)}</span></div>`).join('');
    const pd = n.parentElement ? getComputedStyle(n.parentElement).display : '';
    const flexy = /flex/.test(cs.display);
    const gridy = /grid/.test(cs.display);
    return `<div class="el-box">${ring('mg', 'margin', side('margin'), ring('bd', 'border', side('border', '-width'), ring('pd', 'padding', side('padding'), `<div class="bx ct">${+cw.toFixed(2)} × ${+ch.toFixed(2)}</div>`)))}</div>
<div class="el-sec"><h4>Box</h4>${kv([['display', cs.display], ['position', cs.position], ['box-sizing', cs.boxSizing], ['z-index', cs.zIndex], ['overflow', cs.overflow], ['top', cs.position !== 'static' ? cs.top : ''], ['left', cs.position !== 'static' ? cs.left : '']])}<div class="cp"><span class="pn">on screen</span><span class="pv"><span class="nm">${Math.round(r.left)}</span>, <span class="nm">${Math.round(r.top)}</span></span></div></div>
${flexy ? `<div class="el-sec"><h4>Flex container</h4>${kv([['flex-direction', cs.flexDirection], ['flex-wrap', cs.flexWrap], ['justify-content', cs.justifyContent], ['align-items', cs.alignItems], ['gap', cs.gap]])}<div class="cp"><span class="pn">items</span><span class="pv"><span class="nm">${n.children.length}</span></span></div></div>` : ''}
${gridy ? `<div class="el-sec"><h4>Grid container</h4>${kv([['grid-template-columns', cs.gridTemplateColumns], ['grid-template-rows', cs.gridTemplateRows], ['gap', cs.gap], ['align-items', cs.alignItems]])}<button type="button" class="dv-b el-grid" data-dv="elgrid">${lu('layout-grid')}Outline the cells on the page</button></div>` : ''}
${/flex|grid/.test(pd) ? `<div class="el-sec"><h4>${/grid/.test(pd) ? 'Grid' : 'Flex'} item</h4>${kv([['flex', /flex/.test(pd) ? cs.flex : ''], ['align-self', cs.alignSelf], ['grid-column', /grid/.test(pd) ? cs.gridColumn : ''], ['order', cs.order === '0' ? '' : cs.order]]) || '<div class="cp"><span class="pn">defaults</span><span class="pv">nothing overridden</span></div>'}</div>` : ''}`;
  }
  function listenersOf(n) {
    const out = [];
    const r = root();
    for (let p = n; p; p = p.parentNode) {
      [...p.attributes].filter(a => /^on/i.test(a.name)).forEach(a => out.push({ type: a.name.slice(2), on: p, fn: a.value.slice(0, 60), where: 'inline attribute' }));
      if (p === r) {
        if (isDemo(D.tabNow())) {
          if (n.closest('[data-s]')) out.push({ type: 'click', on: p, fn: 'onShopClick(event)', file: 'src/pages/search.tsx', line: 13 });
          if (n.closest('form')) out.push({ type: 'submit', on: p, fn: 'onSubmit(event)', file: 'src/pages/search.tsx', line: 4 });
        }
        break;
      }
    }
    return out;
  }
  function eventsPane(n) {
    const list = listenersOf(n);
    if (!list.length) return `<div class="empty">${lu('mouse-pointer-click')}<div>Nothing listens for events on this element or above it.</div></div>`;
    return `<div class="el-evs">${list
      .map(e => `<div class="el-ev"><header><b>${h(e.type)}</b><span class="on">${e.on === n ? 'on this element' : `delegated from ${crumbLabel(e.on)}`}</span>${e.file ? `<button type="button" class="src" data-elfile="${e.file}:${e.line}">${h(e.file.split('/').pop())}:${e.line}</button>` : `<span class="src warn">${e.where}</span>`}</header><code>${h(e.fn)}</code></div>`)
      .join('')}</div><p class="el-note">${lu('info')}Bubbling listeners only. Capture-phase listeners and ones added by extensions are not shown here.</p>`;
  }
  const SIDES = [['styles', 'Styles'], ['computed', 'Computed'], ['layout', 'Layout'], ['events', 'Listeners']];
  function sidePanel(n) {
    CAS = null;
    const pane = TREE.side === 'computed' ? computedPane(n) : TREE.side === 'layout' ? layoutPane(n) : TREE.side === 'events' ? eventsPane(n) : stylesPane(n);
    return `<div class="el-side"><div class="dv-tabs">${SIDES.map(([k, l]) => `<button type="button" class="dv-tab${TREE.side === k ? ' on' : ''}" data-elside="${k}">${l}</button>`).join('')}</div><div class="dv-scroll el-pane">${pane}</div></div>`;
  }

  function runFind() {
    const q = TREE.find.trim();
    TREE.hits = [];
    const r = root();
    if (!q || !r) return;
    let hits = [];
    try {
      hits = [...r.querySelectorAll(q)];
      if (r.matches(q)) hits.unshift(r);
    } catch {}
    if (!hits.length) {
      const lq = q.toLowerCase();
      hits = [r, ...r.querySelectorAll('*')].filter(n => {
        const tag = n.outerHTML.slice(0, n.outerHTML.indexOf('>') + 1).toLowerCase();
        const own = [...n.childNodes].filter(c => c.nodeType === 3).map(c => c.textContent).join(' ').toLowerCase();
        return tag.includes(lq) || own.includes(lq);
      });
    }
    TREE.hits = hits.map(pathOf);
    TREE.hit = Math.min(TREE.hit, Math.max(0, TREE.hits.length - 1));
  }
  function goHit(step) {
    if (!TREE.hits.length) return;
    TREE.hit = (TREE.hit + step + TREE.hits.length) % TREE.hits.length;
    const n = nodeAt(TREE.hits[TREE.hit]);
    if (n) {
      reveal(n);
      st.sel.path = TREE.hits[TREE.hit];
    }
    D.paint();
  }

  function elementsHTML() {
    const r = root();
    if (!r) return `<div class="empty">${lu('code-xml')}<div>No page to inspect yet.</div></div>`;
    if (!TREE.expanded.size) {
      TREE.expanded.add('');
      [...r.children].forEach((c, i) => c.children.length && TREE.expanded.add(String(i)));
    }
    if (st.sel.path != null && !nodeAt(st.sel.path)) st.sel.path = null;
    const out = [];
    rowsOf(r, 0, out);
    const n = selNode();
    const wide = D.dev.getBoundingClientRect().width >= 780;
    const count = TREE.find ? (TREE.hits.length ? `${TREE.hit + 1} of ${TREE.hits.length}` : 'no match') : '';
    return `<div class="el${wide ? ' wide' : ''}"><div class="el-main"><div class="el-bar find"><span class="fi">${lu('search')}</span><input class="dv-in" data-keep="elfind" placeholder="Find by text, tag or selector" value="${h(TREE.find)}" spellcheck="false"><span class="cnt">${count}</span><button type="button" class="dv-b" data-dv="elprev" title="Previous match   Shift Enter"${TREE.hits.length ? '' : ' disabled'}>${lu('arrow-up')}</button><button type="button" class="dv-b" data-dv="elnext" title="Next match   Enter"${TREE.hits.length ? '' : ' disabled'}>${lu('arrow-down')}</button><span class="sep"></span><button type="button" class="dv-b" data-dv="elundo" title="${TREE.undo.length ? `Undo: ${h(TREE.undo[TREE.undo.length - 1].label)}   Ctrl Z` : 'Nothing to undo'}"${TREE.undo.length ? '' : ' disabled'}>${lu('undo-2')}</button></div><div class="dv-scroll el-scroll"><div class="el-tree" data-tree data-keep="eltree" tabindex="0">${out.join('')}</div></div>${n ? crumbs(n) : ''}</div>${n ? sidePanel(n) : `<div class="el-side"><div class="empty">${lu('mouse-pointer-click')}<div>Select a node, or press <b>Ctrl Shift C</b> and click something on the page.</div></div></div>`}</div>`;
  };
  V.elements = box => (box.innerHTML = elementsHTML());

  function domEdit(label, fn, back) {
    fn();
    TREE.undo.push({ label, back });
    if (TREE.undo.length > 40) TREE.undo.shift();
    D.paint();
  }
  function selectorOf(n) {
    const r = root();
    const parts = [];
    for (let p = n; p; p = p.parentNode) {
      if (p.id) {
        parts.unshift('#' + CSS.escape(p.id));
        break;
      }
      let s = p.tagName.toLowerCase();
      const cls = [...p.classList].filter(c => c !== 'nisli-hide');
      if (cls.length) s += '.' + cls.slice(0, 2).map(c => CSS.escape(c)).join('.');
      const sib = p.parentElement ? [...p.parentElement.children].filter(x => x.tagName === p.tagName) : [];
      if (sib.length > 1 && !(cls.length && sib.filter(x => cls.slice(0, 2).every(c => x.classList.contains(c))).length === 1)) s += `:nth-of-type(${sib.indexOf(p) + 1})`;
      parts.unshift(s);
      try {
        if (r.querySelectorAll(parts.join(' > ')).length === 1) break;
      } catch {}
      if (p === r) break;
    }
    return parts.join(' > ');
  }
  function xpathOf(n) {
    const r = root();
    const parts = [];
    for (let p = n; p; p = p.parentNode) {
      if (p.id) return `//*[@id="${p.id}"]` + (parts.length ? '/' + parts.join('/') : '');
      const sib = p.parentElement ? [...p.parentElement.children].filter(x => x.tagName === p.tagName) : [];
      parts.unshift(p.tagName.toLowerCase() + (sib.length > 1 ? `[${sib.indexOf(p) + 1}]` : ''));
      if (p === r) break;
    }
    return '//' + parts.join('/');
  }
  function inlineEdit(host, value, opts) {
    const inp = document.createElement(opts.area ? 'textarea' : 'input');
    inp.className = 'el-edit' + (opts.cls ? ' ' + opts.cls : '');
    inp.spellcheck = false;
    inp.value = value;
    if (opts.placeholder) inp.placeholder = opts.placeholder;
    host(inp);
    if (opts.area) inp.style.height = Math.min(340, Math.max(90, inp.scrollHeight + 6)) + 'px';
    else inp.style.width = Math.max(opts.min || 80, value.length * 7 + 26) + 'px';
    inp.focus();
    if (opts.range) inp.setSelectionRange(...opts.range);
    else inp.select();
    const done = ok => {
      if (inp._done) return;
      inp._done = true;
      if (ok) opts.commit(inp.value);
      else D.paint();
    };
    inp.addEventListener('keydown', e => {
      e.stopPropagation();
      if (e.key === 'Escape') return done(false);
      if (e.key === 'Enter' && (!opts.area || e.ctrlKey || e.metaKey)) {
        e.preventDefault();
        return done(true);
      }
      if (opts.key) opts.key(e, inp);
    });
    inp.addEventListener('input', () => !opts.area && (inp.style.width = Math.max(opts.min || 80, inp.value.length * 7 + 26) + 'px'));
    inp.addEventListener('blur', () => done(true));
    return inp;
  }
  function editAttrs(row, n, focusName) {
    const txt = $('.txt', row);
    const raw = [...n.attributes].map(a => `${a.name}="${a.value.replace(/"/g, '&quot;')}"`).join(' ');
    const at = focusName ? raw.indexOf(focusName + '="') : -1;
    const s = at + (focusName || '').length + 2;
    txt.innerHTML = `<span class="et">&lt;<span class="en">${n.tagName.toLowerCase()}</span></span> `;
    inlineEdit(inp => txt.append(inp), raw, {
      min: 160,
      range: at >= 0 ? [s, Math.max(s, raw.indexOf('"', s))] : null,
      commit: v => {
        const tmp = document.createElement('template');
        tmp.innerHTML = `<x ${v}></x>`;
        const x = tmp.content.firstElementChild;
        if (!x) return D.paint();
        const before = [...n.attributes].map(a => [a.name, a.value]);
        const set = list => {
          [...n.attributes].forEach(a => n.removeAttribute(a.name));
          list.forEach(([k, val]) => n.setAttribute(k, val));
        };
        domEdit('edit attributes', () => set([...x.attributes].map(a => [a.name, a.value])), () => set(before));
      },
    });
  }
  function editText(row, node) {
    const txt = $('.txt', row);
    txt.textContent = '';
    const old = node.textContent;
    inlineEdit(inp => txt.append(inp), old.trim(), { commit: v => domEdit('edit text', () => (node.textContent = v), () => (node.textContent = old)) });
  }
  function editHTML(row, n) {
    const hint = document.createElement('div');
    hint.className = 'el-hint';
    hint.innerHTML = '<kbd>Ctrl Enter</kbd> apply <kbd>Esc</kbd> cancel';
    inlineEdit(
      ta => {
        row.replaceWith(ta);
        ta.after(hint);
      },
      n.outerHTML,
      {
        area: true,
        cls: 'html',
        range: [0, 0],
        commit: v => {
          const tmp = document.createElement('template');
          tmp.innerHTML = v.trim();
          const fresh = [...tmp.content.childNodes];
          if (!fresh.length) return D.paint();
          const first = fresh.find(x => x.nodeType === 1);
          domEdit(
            'edit as HTML',
            () => {
              n.replaceWith(...fresh);
              if (first) st.sel.path = pathOf(first);
            },
            () => {
              fresh[0].before(n);
              fresh.forEach(x => x.remove());
              st.sel.path = pathOf(n);
            },
          );
        },
      },
    );
  }
  const hideNode = n => domEdit(n.classList.contains('nisli-hide') ? 'show element' : 'hide element', () => n.classList.toggle('nisli-hide'), () => n.classList.toggle('nisli-hide'));
  function deleteNode(n) {
    if (n === root()) return D.toast('The page root cannot be deleted');
    const parent = n.parentNode;
    const next = n.nextSibling;
    const rows = $$('.el-tree .el-row[data-path]', D.dev).map(x => x.dataset.path);
    const prev = rows[rows.indexOf(pathOf(n)) - 1];
    const prevNode = prev != null ? nodeAt(prev) : parent;
    domEdit(
      'delete element',
      () => {
        n.remove();
        st.sel.path = pathOf(prevNode && prevNode.isConnected ? prevNode : parent);
      },
      () => {
        parent.insertBefore(n, next);
        st.sel.path = pathOf(n);
      },
    );
  }
  function expandAll(n, on) {
    [n, ...n.querySelectorAll('*')].forEach(x => (on ? TREE.expanded.add(pathOf(x)) : TREE.expanded.delete(pathOf(x))));
    D.paint();
  }
  function menuFor(n, x, y) {
    if (!D.N || !D.N.openCtx) return;
    const row = () => $(`.el-tree .el-row[data-path="${pathOf(n)}"]`, D.dev);
    D.N.openCtx(
      [
        ['Edit attributes', 'Enter', () => row() && editAttrs(row(), n)],
        ['Edit as HTML', 'F2', () => row() && editHTML(row(), n)],
        '-',
        ['Copy element', 'Ctrl C', () => D.copy(n.outerHTML, 'Element')],
        ['Copy selector', '', () => D.copy(selectorOf(n), 'Selector')],
        ['Copy JS path', '', () => D.copy(`document.querySelector(${JSON.stringify(selectorOf(n))})`, 'JS path')],
        ['Copy XPath', '', () => D.copy(xpathOf(n), 'XPath')],
        ['Copy styles', '', () => D.copy(cascade(n).blocks.flatMap(b => b.decls.filter(d => !d.dead && !d.off && !b.state)).map(d => `${d.name}: ${d.value};`).join('\n'), 'Styles')],
        '-',
        [n.classList.contains('nisli-hide') ? 'Show element' : 'Hide element', 'H', () => hideNode(n)],
        ['Delete element', 'Del', () => deleteNode(n), n === root()],
        ['Scroll into view', '', () => n.scrollIntoView({ block: 'center', behavior: 'smooth' })],
        '-',
        ['Expand everything inside', 'Alt →', () => expandAll(n, true)],
        ['Collapse everything inside', 'Alt ←', () => expandAll(n, false)],
        '-',
        ['Pin to Notes', '', () => D.addNote({ sev: 'i', title: `<${n.tagName.toLowerCase()}> ${selectorOf(n)}`, detail: n.outerHTML.slice(0, 400) })],
      ],
      x,
      y,
    );
  }
  function blockAt(id) {
    const [g, i] = id.split(':');
    if (!CAS) return null;
    if (g === 'own') return CAS.blocks[Number(i)];
    const grp = CAS.inherited[Number(g.slice(3))];
    return grp ? grp.blocks[Number(i)] : null;
  }
  function nudge(e, inp, live) {
    if (e.key !== 'ArrowUp' && e.key !== 'ArrowDown') return;
    const pos = inp.selectionStart;
    const re = /-?\d*\.?\d+/g;
    let m;
    let hit = null;
    while ((m = re.exec(inp.value))) if (!hit || (m.index <= pos && pos <= m.index + m[0].length)) hit = m;
    if (!hit) return;
    e.preventDefault();
    const step = e.shiftKey ? 10 : e.altKey ? 0.1 : 1;
    const nv = String(+(parseFloat(hit[0]) + (e.key === 'ArrowUp' ? step : -step)).toFixed(2));
    inp.value = inp.value.slice(0, hit.index) + nv + inp.value.slice(hit.index + hit[0].length);
    inp.setSelectionRange(hit.index, hit.index + nv.length);
    live(inp.value);
  }
  function editValue(span) {
    const [id, name] = span.dataset.elval.split('|');
    const b = blockAt(id);
    if (!b) return;
    const k = keyOf(b, name);
    const was = TREE.off.has(k);
    const cur = was ? TREE.off.get(k) : b.style.getPropertyValue(name);
    const imp = b.style.getPropertyPriority(name);
    inlineEdit(inp => span.replaceWith(inp), cur, {
      cls: 'v',
      min: 50,
      key: (e, inp) => nudge(e, inp, v => b.style.setProperty(name, v, imp)),
      commit: v => {
        v = v.trim().replace(/;$/, '');
        if (v === cur) {
          if (!was) b.style.setProperty(name, cur, imp);
          return D.paint();
        }
        domEdit(
          'edit ' + name,
          () => {
            TREE.off.delete(k);
            if (v) b.style.setProperty(name, v, imp);
            else b.style.removeProperty(name);
          },
          () => (was ? (b.style.removeProperty(name), TREE.off.set(k, cur)) : b.style.setProperty(name, cur, imp)),
        );
      },
    });
  }
  function addDecl() {
    const n = selNode();
    const sec = $('.el-rule[data-block="own:0"]', D.dev);
    if (!n || !sec) return;
    const row = document.createElement('div');
    row.className = 'dc adding';
    $('footer', sec).before(row);
    inlineEdit(inp => row.append(inp), '', {
      placeholder: 'property: value',
      min: 160,
      commit: v => {
        const m = v.match(/^\s*([\w-]+)\s*:\s*(.+?)\s*;?\s*$/);
        if (!m) return D.paint();
        const old = n.style.getPropertyValue(m[1]);
        domEdit('add ' + m[1], () => n.style.setProperty(m[1], m[2]), () => (old ? n.style.setProperty(m[1], old) : n.style.removeProperty(m[1])));
      },
    });
  }
  let gridOv = null;
  function showGrid(n) {
    if (gridOv) {
      gridOv.remove();
      gridOv = null;
      return;
    }
    const r = n.getBoundingClientRect();
    gridOv = document.createElement('div');
    gridOv.className = 'el-gridov';
    Object.assign(gridOv.style, { left: r.left + 'px', top: r.top + 'px', width: r.width + 'px', height: r.height + 'px' });
    [...n.children].forEach((c, i) => {
      const cr = c.getBoundingClientRect();
      const cell = document.createElement('i');
      Object.assign(cell.style, { left: cr.left - r.left + 'px', top: cr.top - r.top + 'px', width: cr.width + 'px', height: cr.height + 'px' });
      cell.dataset.n = i + 1;
      gridOv.append(cell);
    });
    document.body.append(gridOv);
    const off = () => {
      if (gridOv) gridOv.remove();
      gridOv = null;
      removeEventListener('scroll', off, true);
    };
    addEventListener('scroll', off, true);
    setTimeout(off, 6000);
  }

  A.elprev = () => goHit(-1);
  A.elnext = () => goHit(1);
  A.elundo = () => {
    const u = TREE.undo.pop();
    if (!u) return;
    u.back();
    D.toast(`Undid ${u.label}`);
    D.paint();
  };
  A.elcls = () => {
    TREE.cls = !TREE.cls;
    D.paint();
  };
  A.eladd = () => addDecl();
  A.elall = () => {
    TREE.all = !TREE.all;
    D.paint();
  };
  A.elgrid = () => {
    const n = selNode();
    if (n) showGrid(n);
  };

  D.after.elements = box => {
    const tree = $('[data-tree]', box);
    if (!tree) return;
    const rowOf = e => e.target.closest('.el-row[data-path]');
    const toggle = path => (TREE.expanded.has(path) ? TREE.expanded.delete(path) : TREE.expanded.add(path));
    tree.addEventListener('click', e => {
      const end = e.target.closest('.el-row[data-close]');
      const path = end ? end.dataset.close : rowOf(e) && rowOf(e).dataset.path;
      if (path == null) return;
      if (e.target.closest('.tw') && !end) {
        if (e.altKey) return expandAll(nodeAt(path), !TREE.expanded.has(path));
        toggle(path);
      }
      st.sel.path = path;
      D.paint();
    });
    tree.addEventListener('dblclick', e => {
      const tx = e.target.closest('.el-row[data-text]');
      if (tx) {
        const [p, i] = tx.dataset.text.split('|');
        const node = nodeAt(p) && nodeAt(p).childNodes[Number(i)];
        return node && editText(tx, node);
      }
      const row = rowOf(e);
      if (!row) return;
      const n = nodeAt(row.dataset.path);
      if (e.target.closest('.ex') && n.childNodes.length === 1 && n.firstChild.nodeType === 3) return editText(row, n.firstChild);
      const at = e.target.closest('[data-ea]');
      if (at || e.target.closest('.en')) return editAttrs(row, n, at && at.dataset.ea);
      if (n.children.length) {
        toggle(row.dataset.path);
        D.paint();
      }
    });
    tree.addEventListener('contextmenu', e => {
      const row = rowOf(e);
      if (!row) return;
      e.preventDefault();
      e.stopPropagation();
      const n = nodeAt(row.dataset.path);
      st.sel.path = row.dataset.path;
      D.paint();
      menuFor(n, e.clientX, e.clientY);
    });
    tree.addEventListener('pointerover', e => {
      const row = rowOf(e) || e.target.closest('.el-row[data-close]');
      D.hoverOn(row ? nodeAt(row.dataset.path ?? row.dataset.close) : null);
    });
    tree.addEventListener('pointerleave', D.hoverOff);
    tree.addEventListener('keydown', e => {
      const stop = () => {
        e.preventDefault();
        e.stopPropagation();
      };
      const n = selNode();
      const rows = $$('.el-row[data-path]', tree).map(x => x.dataset.path);
      const i = rows.indexOf(st.sel.path);
      const go = p => {
        stop();
        if (p == null || p === st.sel.path) return;
        st.sel.path = p;
        D.paint();
      };
      const k = e.key.toLowerCase();
      if (e.key === 'ArrowDown') return go(i < 0 ? rows[0] : rows[Math.min(rows.length - 1, i + 1)]);
      if (e.key === 'ArrowUp') return go(i < 0 ? rows[0] : rows[Math.max(0, i - 1)]);
      if (e.key === 'Home') return go(rows[0]);
      if (e.key === 'End') return go(rows[rows.length - 1]);
      if (k === 'f' && (e.ctrlKey || e.metaKey)) {
        stop();
        const f = $('[data-keep="elfind"]', D.dev);
        return f && (f.focus(), f.select());
      }
      if (k === 'z' && (e.ctrlKey || e.metaKey)) return stop(), A.elundo();
      if (!n) return;
      const path = st.sel.path;
      const row = $(`.el-row[data-path="${path}"]`, tree);
      if (e.key === 'ArrowRight') {
        stop();
        if (e.altKey) return expandAll(n, true);
        if (n.children.length && !TREE.expanded.has(path) && row && !$('.tw.leaf', row)) return toggle(path), D.paint();
        if (TREE.expanded.has(path) && n.children.length) return go(pathOf(n.children[0]));
        return;
      }
      if (e.key === 'ArrowLeft') {
        stop();
        if (e.altKey) return expandAll(n, false);
        if (TREE.expanded.has(path) && row && !$('.tw.leaf', row)) return toggle(path), D.paint();
        if (n !== root()) return go(pathOf(n.parentNode));
        return;
      }
      if (e.key === 'Enter' && row) return stop(), editAttrs(row, n);
      if (e.key === 'F2' && row) return stop(), editHTML(row, n);
      if (e.key === 'Delete' || e.key === 'Backspace') return stop(), deleteNode(n);
      if (k === 'h' && !e.ctrlKey && !e.altKey && !e.metaKey) return stop(), hideNode(n);
      if (k === 'c' && (e.ctrlKey || e.metaKey) && !e.shiftKey && !String(getSelection())) return stop(), D.copy(n.outerHTML, 'Element');
      if (e.key === 'ContextMenu' && row) {
        stop();
        const rr = row.getBoundingClientRect();
        return menuFor(n, rr.left + 40, rr.bottom);
      }
    });
    const find = $('[data-keep="elfind"]', box);
    find.addEventListener('input', () => {
      TREE.find = find.value;
      TREE.hit = 0;
      clearTimeout(TREE._ft);
      TREE._ft = setTimeout(() => {
        runFind();
        const n = TREE.hits.length && nodeAt(TREE.hits[0]);
        if (n) {
          reveal(n);
          st.sel.path = TREE.hits[0];
        }
        D.paint();
      }, 140);
    });
    find.addEventListener('keydown', e => {
      e.stopPropagation();
      if (e.key === 'Enter') {
        e.preventDefault();
        clearTimeout(TREE._ft);
        if (TREE.find !== find.value || !TREE.hits.length) {
          TREE.find = find.value;
          runFind();
          TREE.hit = -1;
        }
        goHit(e.shiftKey ? -1 : 1);
      }
      if (e.key === 'Escape') {
        TREE.find = '';
        TREE.hits = [];
        D.paint();
        const t = $('[data-tree]', D.dev);
        if (t) t.focus({ preventScroll: true });
      }
    });
    const side = $('.el-side', box);
    side.addEventListener('click', e => {
      const tab = e.target.closest('[data-elside]');
      if (tab) {
        TREE.side = tab.dataset.elside;
        return D.paint();
      }
      const cr = e.target.closest('[data-crumb]');
      if (cr) {
        st.sel.path = cr.dataset.crumb;
        return D.paint();
      }
      const ck = e.target.closest('[data-elck]');
      if (ck) {
        const [id, name] = ck.dataset.elck.split('|');
        const b = blockAt(id);
        if (!b) return;
        const k = keyOf(b, name);
        const imp = b.style.getPropertyPriority(name);
        if (TREE.off.has(k)) {
          b.style.setProperty(name, TREE.off.get(k), imp);
          TREE.off.delete(k);
        } else {
          TREE.off.set(k, b.style.getPropertyValue(name));
          b.style.removeProperty(name);
        }
        return D.paint();
      }
      const pv = e.target.closest('[data-elval]');
      if (pv) return editValue(pv);
      const src = e.target.closest('[data-elsrc]');
      if (src) return D.toast(`${src.dataset.elsrc} is the site's own stylesheet`);
      const fl = e.target.closest('[data-elfile]');
      if (fl) {
        const [f, l] = fl.dataset.elfile.split(':');
        D.open('sources');
        return D.openFile && D.openFile(f, Number(l));
      }
      const cl = e.target.closest('input[data-elcls]');
      if (cl) {
        const n = selNode();
        const c = cl.dataset.elcls;
        const off = new Set((n.dataset.offcls || '').split(' ').filter(Boolean));
        if (cl.checked) {
          n.classList.add(c);
          off.delete(c);
        } else {
          n.classList.remove(c);
          off.add(c);
        }
        if (off.size) n.dataset.offcls = [...off].join(' ');
        else delete n.dataset.offcls;
        st.sel.path = pathOf(n);
        return D.paint();
      }
    });
    side.addEventListener('input', e => {
      const t = e.target;
      if (t.dataset.keep === 'elsf') {
        TREE.sf = t.value;
        clearTimeout(TREE._st);
        TREE._st = setTimeout(() => D.paint(), 120);
      } else if (t.dataset.keep === 'elcf') {
        TREE.cf = t.value;
        clearTimeout(TREE._ct);
        TREE._ct = setTimeout(() => D.paint(), 120);
      }
    });
    side.addEventListener('keydown', e => {
      e.stopPropagation();
      if (e.target.dataset.keep !== 'elnewcls' || e.key !== 'Enter') return;
      const n = selNode();
      const v = e.target.value.trim().replace(/^\./, '');
      if (!n || !v) return;
      v.split(/[\s.]+/).filter(Boolean).forEach(c => n.classList.add(c));
      st.sel.path = pathOf(n);
      e.target.value = '';
      D.paint();
    });
    side.addEventListener('pointerover', e => {
      const cr = e.target.closest('[data-crumb]');
      if (cr) return D.hoverOn(nodeAt(cr.dataset.crumb));
      if (e.target.closest('.el-box')) D.hoverOn(selNode());
    });
    side.addEventListener('pointerleave', D.hoverOff);
    const cb = $('.el-crumbs', box);
    if (cb) {
      cb.addEventListener('click', e => {
        const b = e.target.closest('[data-crumb]');
        if (!b) return;
        st.sel.path = b.dataset.crumb;
        D.paint();
      });
      cb.addEventListener('pointerover', e => {
        const b = e.target.closest('[data-crumb]');
        D.hoverOn(b ? nodeAt(b.dataset.crumb) : null);
      });
      cb.addEventListener('pointerleave', D.hoverOff);
      cb.scrollLeft = cb.scrollWidth;
    }
    const sel = $('.el-row.sel', tree);
    if (sel && TREE.shown !== st.sel.path) {
      TREE.shown = st.sel.path;
      const sc = sel.closest('.dv-scroll');
      const r = sel.getBoundingClientRect();
      const s = sc.getBoundingClientRect();
      if (r.top < s.top + 4 || r.bottom > s.bottom - 4) sc.scrollTop += r.top - s.top - s.height / 2 + r.height / 2;
    }
  };
  D.selectedNode = selNode;

  // ---- Network ----
  const TYPE_F = ['all', 'xhr', 'js', 'css', 'img', 'font', 'doc', 'ws'];
  V.network = (box, t) => {
    const list = netOf(t);
    const f = st.netFilter || 'all';
    const q = (st.netQ || '').toLowerCase();
    const rows = list.filter(r => (f === 'all' || r.type === f || (f === 'xhr' && (r.type === 'xhr' || r.type === 'fetch'))) && (!q || r.path.toLowerCase().includes(q) || r.host.toLowerCase().includes(q)));
    const t0 = list.length ? list[0].at : Date.now();
    const span = Math.max(1, ...list.map(r => r.t + r.dur)) || 1000;
    const sel = st.sel.net && rows.find(r => r.id === st.sel.net);
    box.innerHTML = `<div class="dv-tools"><div class="dv-find">${lu('search')}<input data-keep="netq" type="text" placeholder="Filter by URL" value="${h(st.netQ || '')}" spellcheck="false"></div><div class="dv-chips">${TYPE_F.map(x => `<button class="dv-chip${f === x ? ' on' : ''}" data-nf="${x}">${x === 'all' ? 'All' : x.toUpperCase()}</button>`).join('')}</div><button class="dv-b${st.catching ? ' on' : ''}" type="button" data-dv="catch" title="Catch the next request in Forge">${lu('snowflake')}Catch</button><button class="dv-b" type="button" data-dv="clearnet" title="Clear">${lu('trash')}</button></div>
    <div class="dv-split${sel ? '' : ''}"><div class="dv-scroll"><table class="dv-table"><colgroup><col style="width:38%"><col style="width:13%"><col style="width:10%"><col style="width:13%"><col style="width:26%"></colgroup><thead><tr><th>Name</th><th>Status</th><th>Type</th><th>Size</th><th>Waterfall</th></tr></thead><tbody>${rows.map(r => {
      const left = ((r.t - 0) / span) * 100;
      const w = Math.max(1.5, (r.dur / span) * 100);
      const cls = r.st >= 400 ? 'bad' : r.third ? 'third' : '';
      return `<tr data-net="${r.id}" class="${cls}${r.fresh ? ' new' : ''}${st.sel.net === r.id ? ' sel' : ''}"><td title="${h(r.url)}"><span class="m-${r.m.toLowerCase()}">${r.m}</span> ${h(r.path.split('?')[0].split('/').pop() || r.host + '/')}${r.path.includes('?') ? '<span class="tk-c">?…</span>' : ''}</td><td class="st">${r.st === 101 ? '101' : r.st}</td><td class="u">${r.type}</td><td>${kb(r.size)}</td><td><div class="wf"><i class="${r.m !== 'GET' ? 'x' : ''}" style="left:${left}%;width:${w}%"></i></div></td></tr>`;
    }).join('')}</tbody></table>${rows.length ? '' : '<div class="empty">No requests match.</div>'}</div>${sel ? netDetail(sel) : ''}</div>`;
    list.forEach(r => (r.fresh = false));
    void t0;
  };
  function netDetail(r) {
    const tab = st.netTab || 'headers';
    const body = tab === 'headers' ? headersPane(r) : tab === 'response' ? `<pre class="dv-raw">${h(r.res || '(no body captured)')}</pre>` : tab === 'request' ? `<pre class="dv-raw">${h(r.body || '(no request body)')}</pre>` : cookiePane(r);
    return `<div class="dv-detail"><div class="dv-tabs">${['headers', 'request', 'response', 'cookies'].map(x => `<button class="dv-tab${tab === x ? ' on' : ''}" data-nt="${x}">${x[0].toUpperCase() + x.slice(1)}</button>`).join('')}<span style="flex:1"></span><button class="dv-b" type="button" data-dv="forgefrom" title="Open in Forge">${lu('hammer')}</button><button class="dv-b" type="button" data-dv="curl" title="Copy as curl">${lu('copy')}curl</button><button class="dv-b" type="button" data-dv="pinnet" title="Pin to Notes">${lu('pin')}</button></div><div class="dv-scroll">${body}</div></div>`;
  }
  function headersPane(r) {
    const gen = { 'Request URL': r.url, 'Request Method': r.m, 'Status Code': r.st, 'Remote host': r.host + (r.third ? ' (third-party)' : '') };
    return `<div class="dv-kv"><h4>General</h4>${kvRows(gen)}<h4>Response headers</h4>${kvRows(r.rs)}<h4>Request headers</h4>${kvRows(r.rq)}</div>`;
  }
  function kvRows(o) {
    const keys = Object.keys(o || {});
    if (!keys.length) return '<div><b>—</b><span></span></div>';
    return keys.map(k => `<div><b>${h(k)}</b><span>${h(String(o[k]))}</span></div>`).join('');
  }
  function cookiePane(r) {
    const c = r.rq.cookie || r.rq.Cookie || '';
    const set = r.rs['set-cookie'] || '';
    const rows = c.split(/;\s*/).filter(Boolean).map(p => { const [k, ...v] = p.split('='); return { name: k, value: v.join('='), src: 'sent' }; });
    if (set) { const [kv, ...attrs] = set.split(/;\s*/); const [k, ...v] = kv.split('='); rows.push({ name: k, value: v.join('='), src: 'set', attrs: attrs.join('; ') }); }
    return `<table class="dv-table"><thead><tr><th>Name</th><th>Value</th><th>Flags</th></tr></thead><tbody>${rows.map(x => `<tr><td>${h(x.name)}</td><td title="${h(x.value)}">${h(x.value)}</td><td class="${/HttpOnly/i.test(x.attrs || '') ? '' : 'st'}">${h(x.attrs || x.src)}</td></tr>`).join('') || '<tr><td colspan="3">No cookies</td></tr>'}</tbody></table>`;
  }
  D.after.network = box => {
    const sc = $('.dv-scroll', box);
    if (sc && !st.sel.net) sc.scrollTop = sc.scrollHeight;
    const sel = $('.dv-table tr.sel', box);
    if (sel) sel.scrollIntoView({ block: 'nearest' });
  };
  A.catch = () => { st.catching = !st.catching; D.flagTesting(); D.repaint(); D.toast(st.catching ? 'Forge will catch the next request' : 'Catching off'); };
  A.clearnet = () => { const t = D.tabNow(); st.nets.set(t.id, []); st.sel.net = null; D.repaint(); };
  A.curl = () => { const r = curRow(); if (r) D.copy(toCurl(r), 'curl command'); };
  A.pinnet = () => { const r = curRow(); if (r) D.addNote({ sev: r.st >= 400 ? 'm' : 'i', title: `${r.m} ${r.path.split('?')[0]}`, detail: `${r.st} · ${r.host}`, req: clone(r) }); };
  A.forgefrom = () => { const r = curRow(); if (r) { toForge(r); D.open('forge'); } };
  function curRow() { const t = D.tabNow(); return netOf(t).find(r => r.id === st.sel.net); }
  function toCurl(r) {
    const head = Object.entries(r.rq).map(([k, v]) => ` \\\n  -H '${k}: ${v}'`).join('');
    return `curl '${r.url}'${r.m !== 'GET' ? ` \\\n  -X ${r.m}` : ''}${head}${r.body ? ` \\\n  --data-raw '${r.body}'` : ''}`;
  }
  function toPy(r) {
    return `import requests\nrequests.${r.m.toLowerCase()}(\n  "${r.url}",\n  headers=${JSON.stringify(r.rq, null, 2).replace(/\n/g, '\n  ')},${r.body ? `\n  data=${JSON.stringify(r.body)},` : ''}\n)`;
  }
  function toFetch(r) {
    return `fetch("${r.url}", {\n  method: "${r.m}",\n  headers: ${JSON.stringify(r.rq, null, 2).replace(/\n/g, '\n  ')},${r.body ? `\n  body: ${JSON.stringify(r.body)},` : ''}\n  credentials: "include"\n})`;
  }

  // ---- Forge ----
  function toForge(r) {
    st.forge = { m: r.m, url: r.url, rq: clone(r.rq), body: r.body || '', res: null, st: null, dur: null, size: null };
  }
  D.toForge = toForge;
  V.forge = (box, t) => {
    if (st.queue.length && !st.forge) toForge(st.queue[0].r);
    const f = st.forge;
    const copyAs = st.forgeCopy || 'curl';
    box.innerHTML = `<div class="forge"><div class="fg-q">${st.queue.map(q => `<button class="fg-item caught${st.forge && st.forge._id === q.id ? ' on' : ''}" data-caught="${q.id}">${lu('snowflake')}${q.r.m} ${h(q.r.path.split('?')[0].split('/').slice(-1)[0] || '/')}<span style="flex:1"></span></button>`).join('')}${st.catching ? '' : `<button class="fg-item" data-dv="catch">${lu('snowflake')}Catch next</button>`}${st.queue.length ? '' : st.catching ? `<span class="fg-item on">${lu('snowflake')}Waiting for a request…</span>` : ''}</div>
    ${f ? `<div class="fg-ed"><div class="fg-col"><header>Request${st.queue.length ? ' (caught)' : ''}<span class="sp"></span>${st.queue.length ? `<button class="dv-b solid" type="button" data-dv="forgesend">${lu('send')}Send on</button><button class="dv-b" type="button" data-dv="forgedrop">Drop</button>` : `<button class="dv-b solid" type="button" data-dv="forgesend">${lu('send')}Send</button>`}</header><div class="dv-scroll"><div class="fg-line"><input class="dv-in" data-keep="fgline" value="${h(f.m + ' ' + f.url)}" spellcheck="false" style="padding:6px 12px;width:100%"></div><textarea class="fg-text" data-keep="fghead" spellcheck="false" placeholder="Headers">${h(Object.entries(f.rq).map(([k, v]) => k + ': ' + v).join('\n'))}</textarea>${f.m !== 'GET' ? `<header>Body</header><textarea class="fg-text" data-keep="fgbody" spellcheck="false">${h(f.body)}</textarea>` : ''}</div></div>
    <div class="fg-col"><header>Response<span class="sp"></span>${f.st ? `<span class="sev ${f.st >= 400 ? 'h' : 'l'}">${f.st}</span> <span class="tk-c" style="padding:0 8px">${f.dur}ms · ${kb(f.size || 0)}</span>` : ''}<span class="seg2" style="margin-left:6px">${['curl', 'python', 'fetch'].map(x => `<button data-copyas="${x}" class="${copyAs === x ? 'on' : ''}">${x}</button>`).join('')}</span><button class="dv-b" type="button" data-dv="forgecopy" title="Copy request">${lu('copy')}</button></header><div class="dv-scroll">${f.st ? `<pre class="dv-raw">${h(f.res)}</pre>` : `<div class="empty">${lu('send')}<div>Send the request to see the response.<br>Edit the method, URL, headers or body above.</div></div>`}</div></div></div>` : `<div class="empty">${lu('hammer')}<div>Forge lets you catch a request, change it and send it again.</div><button class="dv-b solid" type="button" data-dv="catch">${lu('snowflake')}Catch the next request</button><div style="margin-top:6px">or open it from a row in <b>Network</b>.</div></div>`}
    <details ${st.showRules ? 'open' : ''} style="border-top:1px solid hsl(var(--hue) 40% 92% / .06)"><summary style="padding:8px 12px;cursor:pointer;color:hsl(var(--hue) 18% 70%);font-size:12px">${lu('git-compare')} Match &amp; replace rules (${st.rules.filter(r => r.on).length} on)</summary><div class="fg-rules">${st.rules.map((r, i) => `<div class="fg-rule"><button class="tog small" role="switch" aria-checked="${r.on}" data-rule="${i}"></button><input data-rf="match" data-i="${i}" value="${h(r.match)}" placeholder="match (e.g. X-Role: customer)"><input data-rf="put" data-i="${i}" value="${h(r.put)}" placeholder="replace with"><button class="dv-b" type="button" data-delrule="${i}">${lu('trash')}</button></div>`).join('')}<button class="dv-b" type="button" data-dv="addrule" style="justify-self:start">${lu('git-compare')}Add rule</button></div></details></div>`;
    if (st.forge) st.forge._id = st.queue[0] && st.queue[0].id;
  };
  A.forgesend = (b, box) => {
    readForge(box.target.closest('.dv-view'));
    const f = st.forge;
    const t = D.tabNow();
    const j = jarOf(t);
    const [m, url] = f.m && f.url ? [f.m, f.url] : [f.m, f.url];
    let path;
    try { path = new URL(url).pathname + new URL(url).search; } catch (e) { path = url; }
    const rq = {};
    (st._fghead || '').split('\n').forEach(l => { const i = l.indexOf(':'); if (i > 0) rq[l.slice(0, i).trim().toLowerCase()] = l.slice(i + 1).trim(); });
    const caught = st.queue.length ? st.queue[0] : null;
    const r = D.mk({ m, url, path, rq, body: st._fgbody || f.body, init: 'Forge', t: caught ? caught.r.t : Date.now() - (netOf(t)[0] ? netOf(t)[0].at : Date.now()) });
    const out = D.respond(r, j);
    r.st = out.st; r.rs = out.rs; r.res = out.res; r.size = out.res.length + 180;
    f.res = r.res; f.st = r.st; f.dur = r.dur; f.size = r.size;
    if (caught) { caught.res(r); st.queue.shift(); st.forge = null; if (!st.catching) D.flagTesting(); }
    else D.push(t, r);
    D.repaint();
    D.toast(`Sent · ${r.st}`);
  };
  A.forgedrop = () => { const c = st.queue.shift(); if (c) { c.r.st = 0; c.r.res = '(dropped in Forge)'; c.res(c.r); } st.forge = null; D.flagTesting(); D.repaint(); };
  A.forgecopy = (b, box) => { readForge(box.target.closest('.dv-view')); const f = st.forge; const r = { m: f.m, url: f.url, rq: parseHead(st._fghead || ''), body: st._fgbody || f.body }; const as = st.forgeCopy || 'curl'; D.copy(as === 'python' ? toPy(r) : as === 'fetch' ? toFetch(r) : toCurl(r), as); };
  A.addrule = (b, box) => { readForge(box.target.closest('.dv-view')); st.rules.push({ on: true, where: 'header', match: '', put: '' }); st.showRules = true; D.repaint(); };
  function parseHead(s) { const o = {}; s.split('\n').forEach(l => { const i = l.indexOf(':'); if (i > 0) o[l.slice(0, i).trim().toLowerCase()] = l.slice(i + 1).trim(); }); return o; }
  function readForge(view) {
    if (!st.forge || !view) return;
    const line = $('[data-keep="fgline"]', view);
    const head = $('[data-keep="fghead"]', view);
    const body = $('[data-keep="fgbody"]', view);
    if (line) { const v = line.value.trim(); const sp = v.indexOf(' '); st.forge.m = sp > 0 ? v.slice(0, sp) : 'GET'; st.forge.url = sp > 0 ? v.slice(sp + 1).trim() : v; }
    if (head) st._fghead = head.value;
    if (body) st._fgbody = body.value;
  }
  D.after.forge = view => {
    $$('[data-caught]', view).forEach(b => b.addEventListener('click', () => { const q = st.queue.find(x => x.id == b.dataset.caught); if (q) { toForge(q.r); D.repaint(); } }));
    $$('[data-copyas]', view).forEach(b => b.addEventListener('click', () => { st.forgeCopy = b.dataset.copyas; D.repaint(); }));
    view.addEventListener('click', e => {
      const tg = e.target.closest('[data-rule]');
      if (tg) { st.rules[tg.dataset.rule].on = !st.rules[tg.dataset.rule].on; st.showRules = true; D.repaint(); }
      const del = e.target.closest('[data-delrule]');
      if (del) { st.rules.splice(del.dataset.delrule, 1); st.showRules = true; D.repaint(); }
    });
    view.addEventListener('input', e => { const f = e.target.closest('[data-rf]'); if (f) { st.rules[f.dataset.i][f.dataset.rf] = f.value; } });
    const d = $('details', view);
    if (d) d.addEventListener('toggle', () => (st.showRules = d.open));
  };
  D.after.forge2 = () => {};
  D.freezeForge = () => {};

  // frost animation when a request is caught
  const origOpen = D.open;
  let lastQ = 0;
  setInterval(() => {
    if (st.queue.length > lastQ && st.open && st.view === 'forge') {
      const col = $('.fg-col .dv-scroll', D.dev);
      if (col && col.parentNode && !$('.frost', col.parentNode)) {
        const fr = document.createElement('div');
        fr.className = 'frost';
        fr.innerHTML = `${lu('snowflake')}<span>${lu('snowflake')}Caught</span>`;
        col.parentNode.style.position = 'relative';
        col.parentNode.append(fr);
        setTimeout(() => { fr.classList.add('thaw'); setTimeout(() => fr.remove(), 600); }, 900);
      }
    }
    lastQ = st.queue.length;
  }, 200);
  void origOpen;

  // ---- Console ----
  V.console = (box, t) => {
    const demo = isDemo(t);
    const con = demo ? st.con : [{ k: 'i', t: 'Console output for ' + t.host + ' shows here in the real browser.', src: '' }];
    box.innerHTML = `<div class="dv-tools"><div class="dv-find">${lu('search')}<input data-keep="conq" type="text" placeholder="Filter" value="${h(st.conQ || '')}" spellcheck="false"></div><div class="dv-chips"><button class="dv-chip${!st.conLvl || st.conLvl === 'all' ? ' on' : ''}" data-cl="all">All</button><button class="dv-chip${st.conLvl === 'w' ? ' on' : ''}" data-cl="w">Warnings</button><button class="dv-chip${st.conLvl === 'e' ? ' on' : ''}" data-cl="e">Errors</button></div><button class="dv-b" type="button" data-dv="conclear">${lu('trash')}</button></div><div class="dv-con" data-con>${con.filter(c => (!st.conLvl || st.conLvl === 'all' || c.k === st.conLvl) && (!st.conQ || c.t.toLowerCase().includes(st.conQ.toLowerCase()))).map(c => `<div class="${c.k}">${c.k === 'e' ? lu('circle-alert') : c.k === 'w' ? lu('triangle-alert') : ''}<span>${h(c.t)}</span>${c.src ? `<span class="src">${h(c.src)}</span>` : ''}</div>`).join('')}</div><div class="dv-prompt">${lu('chevron-right')}<input class="dv-in" data-keep="coninput" placeholder="Run an expression (demo)" spellcheck="false"></div>`;
  };
  D.after.console = box => { const c = $('[data-con]', box); if (c) c.scrollTop = c.scrollHeight; const inp = $('[data-keep="coninput"]', box); if (inp) inp.addEventListener('keydown', e => { if (e.key === 'Enter' && inp.value.trim()) { const v = inp.value.trim(); st.con.push({ k: 'u', t: '› ' + v, src: '' }); st.con.push({ k: 'r', t: fakeEval(v), src: '' }); inp.value = ''; D.repaint(); } }); };
  A.conclear = () => { st.con = []; D.repaint(); };
  function fakeEval(v) {
    if (/^\s*\$0\s*$/.test(v)) { const n = D.selectedNode && D.selectedNode(); return n ? n.outerHTML.slice(0, 300) + (n.outerHTML.length > 300 ? '…' : '') : 'undefined   (select a node in Elements first)'; }
    if (/document\.cookie/.test(v)) { const j = jarOf(D.tabNow()); return `'session=demo-sess-${j.id}-0000; cart_id=c-${j.uid}'`; }
    if (/location\.href/.test(v)) return `'https://${HOST}/'`;
    if (/localStorage/.test(v)) return "Storage {token: '…', theme: 'light', length: 2}";
    if (/1\s*\+\s*1/.test(v)) return '2';
    if (/navigator\.userAgent/.test(v)) return "'Mozilla/5.0 … Nisli'";
    return '‹ demo console — try document.cookie, localStorage, location.href ›';
  }

  // ---- Sources (+ debugger) ----
  const FILES = {
    'src/pages/search.tsx': { rec: true, map: true, code: `import { api } from "../api/client";\nimport { render } from "../ui";\n\nexport function SearchPage(q: string) {\n  const box = document.querySelector("#results");\n  // source of user input: the ?q= query param\n  const term = new URLSearchParams(location.search).get("q");\n  // reaches a sink below without escaping\n  box.innerHTML = "Results for " + term;\n  return term;\n}\n\nasync function addToCart(sku: string, price: number) {\n  // breakpoint lands here\n  const r = await api.post("/api/v2/cart", { sku, qty: 1, price });\n  updateBadge(r.ok);\n}\n\nfunction updateBadge(ok: boolean) {\n  const c = document.querySelector("#cart-count");\n  c.textContent = String(Number(c.textContent) + 1);\n}` },
    'src/api/client.ts': { rec: true, map: true, code: `const BASE = "/api/v2";\n// demo credential left in the bundle\nexport const STRIPE_KEY = "pk_live_51Nf0ExAmPlEdemoKeyDoNotUse0000";\nconst INTERNAL = "https://admin.acme-internal.test";\n\nexport const api = {\n  async post(path: string, body: unknown) {\n    const res = await fetch(BASE + path, {\n      method: "POST",\n      headers: {\n        "content-type": "application/json",\n        "x-role": "customer",\n      },\n      credentials: "include",\n      body: JSON.stringify(body),\n    });\n    return res.json();\n  },\n  get: (p: string) => fetch(BASE + p, { credentials: "include" }).then(r => r.json()),\n};` },
    'static/js/vendor.9c1e.js': { code: `/* bundled vendor code (minified) */\n!function(e){var t={};function n(r){…}}([function(e,t,n){\n  // analytics beacon\n  var AWS = "AKIAIOSFODNN7EXAMPLE";\n  navigator.sendBeacon("https://track.demo-analytics.test/collect");\n}]);` },
    'static/js/app.4f2a.js': { code: `(()=>{"use strict";/* app bundle */\nconst cfg={api:"/api/v2",flags:{beta:true}};\nconsole.log("[app] Acme Shop v4.2.0 booted");\n/* … 1400 more lines … */})();` },
  };
  V.sources = (box, t) => {
    if (!st.srcFile || !FILES[st.srcFile]) st.srcFile = 'src/pages/search.tsx';
    const tree = Object.keys(FILES);
    box.innerHTML = `<div class="dv-src"><div>${st.paused ? pausedBar() : ''}<div class="dv-tools" style="min-height:34px"><button class="dv-b${st.xhrBp.on ? ' on' : ''}" type="button" data-dv="xhrbp" title="Pause on matching fetch/XHR">${lu('circle-dot')}XHR</button><button class="dv-b${st.domBp.on ? ' on' : ''}" type="button" data-dv="dombp" title="Pause on a DOM change">${lu('circle-dot')}DOM</button></div><div class="dv-files">${tree.map(f => `<button class="dv-file${st.srcFile === f ? ' on' : ''}${FILES[f].rec ? ' rec' : ''}" data-file="${f}">${lu('file-code')}${h(f)}${FILES[f].map ? '<em>map</em>' : ''}</button>`).join('')}</div></div><div class="dv-scroll"><div class="dv-code" data-code>${codeLines(st.srcFile)}</div></div></div>`;
  };
  function pausedBar() {
    const p = st.paused;
    return `<div class="paused">${lu('pause')}<b>Paused — ${h(p.why)}</b><button class="dv-b" type="button" data-dv="stepinto" title="Step over">${lu('corner-down-right')}</button><button class="dv-b solid" type="button" data-dv="resume">${lu('play')}Resume</button></div>${p.stack ? `<div class="dv-kv" style="padding:6px 12px"><h4>Call stack</h4>${p.stack.map((s, i) => `<div class="${i === (p.step || 0) ? 'flag' : ''}"><b>${h(s[0])}</b><span>${h(s[1])}</span></div>`).join('')}</div>` : ''}`;
  }
  function codeLines(file) {
    const f = FILES[file];
    const bps = st.bps && st.bps[file] ? st.bps[file] : new Set();
    const hot = st.paused && st.paused.file === file ? st.paused.line : 0;
    return f.code.split('\n').map((l, i) => `<div class="ln${bps.has(i + 1) ? ' bp' : ''}${hot === i + 1 ? ' here flash' : ''}" data-line="${i + 1}"><span class="cc">${hl(l) || ' '}</span></div>`).join('');
  }
  function hl(l) {
    if (/^\s*(\/\/|\/\*|\*)/.test(l)) return `<span class="tk-c">${h(l)}</span>`;
    return h(l)
      .replace(/(&quot;[^&]*?&quot;|&#39;[^&]*?&#39;|`[^`]*`)/g, '<span class="tk-s">$1</span>')
      .replace(/\b(const|let|var|function|return|async|await|export|import|from|new|if|else|for|of)\b/g, '<span class="tk-k">$1</span>')
      .replace(/\b(\d+(?:\.\d+)?)\b/g, '<span class="tk-n">$1</span>');
  }
  D.openFile = (file, line) => { if (FILES[file]) { st.srcFile = file; if (st.open) D.repaint(); setTimeout(() => { const el = $(`.dv-code [data-line="${line}"]`, D.dev); if (el) el.scrollIntoView({ block: 'center' }); }, 30); } };
  D.after.sources = box => {
    const code = $('[data-code]', box);
    if (code) code.addEventListener('click', e => {
      const ln = e.target.closest('.ln');
      if (!ln) return;
      const n = Number(ln.dataset.line);
      st.bps = st.bps || {};
      st.bps[st.srcFile] = st.bps[st.srcFile] || new Set();
      const s = st.bps[st.srcFile];
      if (s.has(n)) s.delete(n); else s.add(n);
      ln.classList.toggle('bp');
    });
    const here = $('.ln.here', box);
    if (here) here.scrollIntoView({ block: 'center' });
  };
  A.xhrbp = () => { st.xhrBp.on = !st.xhrBp.on; D.repaint(); D.toast(st.xhrBp.on ? `Will pause on fetch to ${st.xhrBp.match}` : 'XHR breakpoint off'); };
  A.dombp = () => { st.domBp.on = !st.domBp.on; D.repaint(); D.toast(st.domBp.on ? `Will pause on changes to ${st.domBp.match}` : 'DOM breakpoint off'); };
  A.stepinto = () => { if (st.paused && st.paused.stack) { st.paused.step = Math.min((st.paused.step || 0) + 1, st.paused.stack.length - 1); D.repaint(); } };

  // ---- Storage ----
  V.storage = (box, t) => {
    const j = jarOf(t);
    const kind = st.storeKind || 'cookies';
    const cookies = [
      { n: 'session', v: `demo-sess-${j.id}-0000`, d: HOST, http: true, sec: true, ss: 'Lax' },
      { n: 'cart_id', v: `c-${j.uid}`, d: HOST, http: false, sec: true, ss: 'Lax' },
      { n: 'theme', v: 'light', d: HOST, http: false, sec: false, ss: 'None' },
      { n: '_ga', v: 'GA1.2.demo.' + (1700000000 + j.uid), d: '.demo-analytics.test', http: false, sec: false, ss: 'None' },
    ];
    const local = { token: token(j).slice(0, 36) + '…', theme: 'light', recent: '["A-12","C-31"]', consent: 'true' };
    const body = kind === 'cookies'
      ? `<table class="dv-table"><thead><tr><th>Name</th><th>Value</th><th>Domain</th><th>Flags</th></tr></thead><tbody>${cookies.map(c => `<tr class="${c.http && c.sec ? '' : 'warn'}"><td>${h(c.n)}</td><td contenteditable title="${h(c.v)}">${h(c.v)}</td><td class="u">${h(c.d)}</td><td class="st">${[c.http ? 'HttpOnly' : '', c.sec ? 'Secure' : '✗Secure', 'SS=' + c.ss].filter(Boolean).join(' ')}</td></tr>`).join('')}</tbody></table>`
      : kind === 'local'
      ? `<table class="dv-table"><thead><tr><th>Key</th><th>Value</th></tr></thead><tbody>${Object.entries(local).map(([k, v]) => `<tr><td>${h(k)}</td><td contenteditable title="${h(v)}">${h(v)}</td></tr>`).join('')}</tbody></table>`
      : `<div class="empty">${lu('database')}<div>IndexedDB · <b>acme-db</b><br>object stores: <b>cart</b>, <b>viewed</b> (demo)</div></div>`;
    box.innerHTML = `<div class="dv-tools"><div class="dv-chips">${[['cookies', 'Cookies'], ['local', 'Local storage'], ['idb', 'IndexedDB']].map(([k, l]) => `<button class="dv-chip${kind === k ? ' on' : ''}" data-sk="${k}">${l}</button>`).join('')}</div></div><div class="dv-scroll">${body}</div>`;
  };

  // ---- X-ray ----
  D.xrayFindings = t => {
    if (!isDemo(t)) {
      const g = grade(t) || 'B';
      const common = [{ cat: 'Headers', sev: g === 'A' ? 'l' : 'm', title: 'HSTS', detail: g === 'A' ? 'Strict-Transport-Security is set.' : 'No Strict-Transport-Security header.', why: 'It forces browsers to use HTTPS and resist downgrade attacks.' }];
      return common;
    }
    return [
      { cat: 'CSP', sev: 'h', title: "Content-Security-Policy allows 'unsafe-inline'", detail: "script-src 'self' 'unsafe-inline' cdn-demo.test", why: "With 'unsafe-inline', injected inline scripts run, so one HTML injection becomes script execution." },
      { cat: 'Mixed', sev: 'h', title: 'Insecure image on a secure page', detail: 'http://img.acme-cdn.test/hero.jpg', why: 'Anything loaded over plain HTTP can be read or swapped by anyone on the network.' },
      { cat: 'Cookies', sev: 'm', title: 'cart_id cookie is readable by scripts', detail: 'cart_id · no HttpOnly flag', why: 'A script (or an XSS payload) can read it; session-like cookies should be HttpOnly.' },
      { cat: 'CORS', sev: 'm', title: 'Reflected Origin with credentials', detail: "Access-Control-Allow-Origin mirrors the request Origin + Allow-Credentials: true", why: 'Any site can make credentialed calls and read the responses.' },
      { cat: 'Headers', sev: 'm', title: 'No Strict-Transport-Security', detail: 'HSTS header missing', why: 'Browsers may fall back to HTTP, which can be downgraded.' },
      { cat: 'TLS', sev: 'l', title: 'TLS 1.2, cert valid 61 days', detail: 'R3 · ECDSA P-256 · expires in 61 days', why: 'Healthy, but TLS 1.3 is preferred and a short renewal window is worth watching.' },
      { cat: 'Headers', sev: 'l', title: 'Server and framework disclosed', detail: 'Server: nginx/1.18.0 · X-Powered-By: Express', why: 'Version banners help an attacker match known vulnerabilities.' },
    ];
  };
  const CATS = ['CSP', 'Headers', 'TLS', 'Cookies', 'CORS', 'Mixed'];
  function gradeScore(list) {
    const pts = list.reduce((a, f) => a + (f.sev === 'h' ? 26 : f.sev === 'm' ? 12 : 3), 0);
    return Math.max(8, 100 - pts);
  }
  V.xray = (box, t) => {
    const list = D.xrayFindings(t);
    const g = grade(t);
    const score = gradeScore(list);
    const col = g === 'A' || g === 'B' ? 'var(--sev-l)' : g === 'C' ? 'var(--sev-m)' : 'var(--sev-h)';
    const cf = st.xrayCat || 'all';
    const shown = list.filter(f => cf === 'all' || f.cat === cf);
    const circ = 2 * Math.PI * 42;
    box.innerHTML = `<div class="dv-scroll" data-xray><div class="xr-top"><div class="ring" style="--c:${col}"><svg viewBox="0 0 100 100"><circle class="bg" cx="50" cy="50" r="42"></circle><circle class="fg" cx="50" cy="50" r="42" stroke-dasharray="${circ}" stroke-dashoffset="${circ}" data-ring="${circ * (1 - score / 100)}"></circle></svg><b>${g}</b></div><div><h3>${h(t.host)}</h3><p>${list.filter(f => f.sev === 'h').length} high · ${list.filter(f => f.sev === 'm').length} medium · ${list.filter(f => f.sev === 'l').length} low. Security score ${score}/100.</p></div><span style="flex:1"></span><button class="dv-b" type="button" data-dv="xrayrescan" title="Scan again">${lu('scan-line')}Rescan</button></div>
    <div class="xr-cats"><button class="xr-cat${cf === 'all' ? ' on' : ''}" data-xc="all"><span>All</span><b>${list.length}</b></button>${CATS.map(c => { const n = list.filter(f => f.cat === c).length; const worst = list.filter(f => f.cat === c).sort((a, b) => 'hml'.indexOf(a.sev) - 'hml'.indexOf(b.sev))[0]; return `<button class="xr-cat${cf === c ? ' on' : ''}" data-xc="${c}" style="--c:${worst ? (worst.sev === 'h' ? 'var(--sev-h)' : worst.sev === 'm' ? 'var(--sev-m)' : 'var(--sev-l)') : 'var(--vapor)'}"><span>${c}</span><b>${n}</b></button>`; }).join('')}</div>
    <div class="dv-cards" data-cards>${shown.map((f, i) => card(f, i)).join('')}</div></div>`;
  };
  function card(f, i) {
    return `<section class="dv-card drop sev-${f.sev}" style="--i:${i}"><header>${sev(f.sev)}<b>${h(f.title)}</b><button class="dv-b" type="button" data-pinf="${btoa(unescape(encodeURIComponent(JSON.stringify(f))))}" title="Pin to Notes">${lu('pin')}</button></header>${f.detail ? `<p><code>${h(f.detail)}</code></p>` : ''}<p class="why">${h(f.why)}</p></section>`;
  }
  D.after.xray = box => {
    const ring = $('[data-ring]', box);
    if (ring) requestAnimationFrame(() => (ring.style.strokeDashoffset = ring.dataset.ring));
    if (!st.xrayScanned || st.xrayScanned !== D.tabNow().id) runSweep(box);
  };
  function runSweep(box) {
    const t = D.tabNow();
    st.xrayScanned = t.id;
    const cards = $('[data-cards]', box);
    const scroll = $('[data-xray]', box);
    if (!cards || !isDemo(t)) return;
    const sweep = document.createElement('div');
    sweep.className = 'xr-sweep';
    scroll.style.position = 'relative';
    scroll.append(sweep);
    const m = N_motion();
    sweep.animate([{ top: '0px' }, { top: scroll.clientHeight - 2 + 'px' }], { duration: 900 * m, easing: 'cubic-bezier(.4,0,.3,1)' }).onfinish = () => sweep.remove();
  }
  function N_motion() { return D.N ? D.N.M() : 1; }
  A.xrayrescan = () => { st.xrayScanned = null; D.repaint(); };
  A.pinf = b => { const f = JSON.parse(decodeURIComponent(escape(atob(b.dataset.pinf)))); D.addNote({ sev: f.sev, title: f.title, detail: (f.detail ? f.detail + ' — ' : '') + f.why, cat: 'X-ray · ' + f.cat }); };

  // ---- Secrets ----
  D.secretList = t => {
    if (!isDemo(t)) return [];
    return [
      { sev: 'h', kind: 'Stripe live key', value: 'pk_live_51Nf0ExAmPlEdemoKeyDoNotUse0000', where: 'static/js/client.ts:3', line: 3, file: 'src/api/client.ts' },
      { sev: 'h', kind: 'AWS access key id', value: 'AKIAIOSFODNN7EXAMPLE', where: 'static/js/vendor.9c1e.js', file: 'static/js/vendor.9c1e.js' },
      { sev: 'm', kind: 'JWT (session token)', value: token(jarOf(t)).slice(0, 48) + '…', where: 'localStorage.token', file: '' },
      { sev: 'm', kind: 'Internal hostname', value: 'https://admin.acme-internal.test', where: 'src/api/client.ts:4', line: 4, file: 'src/api/client.ts' },
      { sev: 'l', kind: 'Source map exposed', value: '/static/js/app.4f2a.js.map', where: 'Response header: SourceMap', file: '' },
      { sev: 'l', kind: 'CSRF token in HTML', value: 'demo-csrf-0000', where: 'form.s-login input[name=csrf]', file: '' },
    ];
  };
  V.secrets = (box, t) => {
    const list = D.secretList(t);
    box.innerHTML = `<div class="dv-tools"><span style="padding:0 6px;color:hsl(var(--hue) 18% 66%);font-size:12px">${list.length} potential secrets in scripts and responses</span><span style="flex:1"></span><button class="dv-b" type="button" data-dv="pinallsec" title="Pin all to Notes">${lu('pin')}Pin all</button></div><div class="dv-cards">${list.map((s, i) => `<section class="dv-card drop sev-${s.sev}" style="--i:${i}"><header>${sev(s.sev)}<b>${h(s.kind)}</b><button class="dv-b" type="button" data-sec-dec="${i}" title="Decode">${lu('binary')}</button>${s.file ? `<button class="dv-b" type="button" data-sec-src="${i}" title="Open in Sources">${lu('file-code')}</button>` : ''}<button class="dv-b" type="button" data-sec-copy="${i}">${lu('copy')}</button></header><p><code>${h(s.value)}</code></p><p class="loc">Found in ${h(s.where)}</p></section>`).join('')}</div>`;
    st.seenSecrets = list.length;
  };
  D.after.secrets = (box, t) => {
    const list = D.secretList(t);
    box.addEventListener('click', e => {
      const d = e.target.closest('[data-sec-dec]'); const s = e.target.closest('[data-sec-src]'); const c = e.target.closest('[data-sec-copy]');
      if (d) { D.decodeText(list[d.dataset.secDec].value); D.open('decoder'); }
      else if (s) { const x = list[s.dataset.secSrc]; D.openFile(x.file, x.line || 1); D.open('sources'); }
      else if (c) D.copy(list[c.dataset.secCopy].value, list[c.dataset.secCopy].kind);
    });
  };
  A.pinallsec = () => { D.secretList(D.tabNow()).forEach(s => D.addNote({ sev: s.sev, title: s.kind, detail: s.value + ' — ' + s.where, cat: 'Secrets' })); };

  // ---- Endpoints ----
  V.endpoints = (box, t) => {
    const seen = netOf(t).filter(r => /\/api\/|graphql/.test(r.path) || r.type === 'ws');
    const fromCode = [
      { m: ['GET'], path: '/api/v2/me', src: 'client.ts' },
      { m: ['GET'], path: '/api/v2/products', src: 'client.ts' },
      { m: ['POST'], path: '/api/v2/cart', src: 'search.tsx' },
      { m: ['GET'], path: '/api/v2/orders/{id}', src: 'orders.tsx' },
      { m: ['GET'], path: '/api/v2/admin/users', src: 'client.ts', ghost: true },
      { m: ['POST'], path: '/api/v2/login', src: 'login.tsx' },
      { m: ['DELETE'], path: '/api/v2/orders/{id}', src: 'orders.tsx', ghost: true },
      { m: ['POST'], path: '/graphql', src: 'gql.ts' },
      { m: ['GET'], path: '/api/v2/notifications', src: 'client.ts' },
    ];
    const map = {};
    const norm = p => p.replace(/\/\d+(?=\/|$)/g, '/{id}').split('?')[0];
    for (const e of fromCode) { const key = norm(e.path); map[key] = map[key] || { path: key, ms: new Set(), srcs: new Set(), ghost: e.ghost, seen: false }; e.m.forEach(m => map[key].ms.add(m)); map[key].srcs.add(e.src); if (e.ghost) map[key].ghost = true; }
    for (const r of seen) { const key = norm(r.path); map[key] = map[key] || { path: key, ms: new Set(), srcs: new Set(), seen: false }; map[key].ms.add(r.m === 'GET' && r.type === 'ws' ? 'WS' : r.m); map[key].seen = true; map[key].ghost = false; }
    const items = Object.values(map).sort((a, b) => (a.ghost ? 1 : 0) - (b.ghost ? 1 : 0) || a.path.localeCompare(b.path));
    box.innerHTML = `<div class="dv-tools"><span style="padding:0 6px;color:hsl(var(--hue) 18% 66%);font-size:12px">${Object.keys(map).length} endpoints · ${Object.values(map).filter(e => e.ghost).length} only in code (never called)</span><span style="flex:1"></span><button class="dv-b" type="button" data-dv="epcopy">${lu('copy')}Copy list</button></div><div class="dv-scroll"><div style="padding:8px 0">${items.map(e => `<div class="ep-row${e.ghost ? ' ghost' : ''}"><span class="mth">${[...e.ms].map(m => `<i class="m-${m.toLowerCase()}">${m}</i>`).join('')}</span><span class="pth">${h(e.path)}</span><span class="src">${e.ghost ? 'in code, not seen' : [...e.srcs].join(', ') || (e.seen ? 'traffic' : '')}</span><button class="dv-b" type="button" data-ep-forge="${e.path}" title="Try in Forge">${lu('hammer')}</button></div>`).join('')}</div></div>`;
  };
  D.after.endpoints = box => box.addEventListener('click', e => { const b = e.target.closest('[data-ep-forge]'); if (b) { const p = b.dataset.epForge.replace('{id}', '10442'); toForge(D.mk({ m: 'GET', path: p, rq: api('GET', p, jarOf(D.tabNow())).rq })); D.open('forge'); } });
  A.epcopy = () => { D.copy($$('.ep-row .pth', D.dev).map(n => n.textContent).join('\n'), 'Endpoint list'); };

  // ---- Tap (postMessage + WebSocket) ----
  V.tap = (box, t) => {
    const ch = st.tapCh || 'all';
    const list = st.frames.filter(f => ch === 'all' || f.ch === ch).slice(-120);
    box.innerHTML = `<div class="dv-tools"><div class="dv-chips">${[['all', 'All'], ['ws', 'WebSocket'], ['pm', 'postMessage']].map(([k, l]) => `<button class="dv-chip${ch === k ? ' on' : ''}" data-tap="${k}">${l}</button>`).join('')}</div><span style="flex:1"></span><button class="dv-b" type="button" data-dv="tapsend" title="Send a frame">${lu('send')}Send frame</button></div><div class="dv-scroll"><table class="dv-table"><colgroup><col style="width:44px"><col style="width:70px"><col><col style="width:60px"></colgroup><thead><tr><th></th><th>Ch</th><th>Data</th><th>Time</th></tr></thead><tbody>${list.map(f => `<tr class="${f.fresh ? 'new' : ''}${f.flag ? ' warn' : ''}" data-frame="${f.id}"><td style="color:${f.dir === 'in' ? 'var(--sev-l)' : 'var(--accent)'}">${lu(f.dir === 'in' ? 'arrow-down' : 'arrow-up')}</td><td class="u">${f.ch === 'ws' ? 'WS' : 'PM'}</td><td title="${h(f.data)}">${h(f.data)}${f.flag ? ` <span class="warn" style="color:var(--sev-m)">⚠</span>` : ''}</td><td class="u">${when(f.at)}</td></tr>`).join('')}</tbody></table></div>${st.tapSel ? tapDetail(list.find(f => f.id === st.tapSel)) : ''}`;
    st.frames.forEach(f => (f.fresh = false));
  };
  function tapDetail(f) {
    if (!f) return '';
    return `<div class="dv-detail"><div class="dv-tabs"><button class="dv-tab on">${f.ch === 'ws' ? 'Frame' : 'Message'}</button><span style="flex:1"></span><button class="dv-b" type="button" data-dv="tapresend" title="Resend / edit">${lu('redo')}Resend</button><button class="dv-b" type="button" data-dv="tappin">${lu('pin')}</button></div><div class="dv-scroll"><div class="dv-kv"><div><b>Direction</b><span>${f.dir === 'in' ? 'received' : 'sent'}</span></div><div><b>Channel</b><span>${f.ch === 'ws' ? 'WebSocket wss://' + HOST + '/live' : 'postMessage'}</span></div>${f.from ? `<div class="flag"><b>Origin</b><span>${h(f.from)}</span></div>` : ''}${f.flag ? `<div class="flag"><b>Note</b><span>${h(f.flag)}</span></div>` : ''}</div><pre class="dv-raw">${h(pretty(f.data))}</pre></div></div>`;
  }
  function pretty(s) { try { return JSON.stringify(JSON.parse(s), null, 2); } catch (e) { return s; } }
  D.after.tap = box => { box.addEventListener('click', e => { const r = e.target.closest('[data-frame]'); if (r) { st.tapSel = Number(r.dataset.frame); D.repaint(); } }); const sc = $('.dv-scroll', box); if (sc && !st.tapSel) sc.scrollTop = sc.scrollHeight; };
  A.tapsend = () => { st.frames.push({ id: ++st.seq, dir: 'out', ch: 'ws', at: Date.now(), data: '{"type":"ping","n":' + st.tick + '}', fresh: true }); D.repaint(); };
  A.tapresend = () => { const f = st.frames.find(x => x.id === st.tapSel); if (f) { st.frames.push({ ...f, id: ++st.seq, dir: 'out', at: Date.now(), fresh: true }); D.toast('Frame resent'); D.repaint(); } };
  A.tappin = () => { const f = st.frames.find(x => x.id === st.tapSel); if (f) D.addNote({ sev: f.flag ? 'm' : 'i', title: (f.ch === 'ws' ? 'WS frame' : 'postMessage') + ' ' + f.dir, detail: f.data + (f.flag ? ' — ' + f.flag : ''), cat: 'Tap' }); };

  // ---- Sinks (DOM XSS tracer) ----
  V.sinks = (box, t) => {
    box.innerHTML = `<div class="dv-tools"><button class="tog small" role="switch" aria-checked="${st.tracer}" data-dv="tracer"></button><span style="padding:0 6px;color:hsl(var(--hue) 18% 70%);font-size:12px">Watch risky calls (innerHTML, eval, document.write, postMessage)</span><span style="flex:1"></span><button class="dv-b" type="button" data-dv="trydom" title="Send a test payload through the search box">${lu('crosshair')}Try a payload</button></div>${st.sinks.length ? `<div class="dv-scroll"><table class="dv-table"><colgroup><col style="width:34%"><col style="width:26%"><col><col style="width:60px"></colgroup><thead><tr><th>Source → Sink</th><th>Where</th><th>Value reached</th><th></th></tr></thead><tbody>${st.sinks.map(s => `<tr class="${s.canary === 'raw' ? 'bad' : ''}"><td><span class="tk-a">${h(s.source)}</span> → <span class="tk-t">${h(s.sink)}</span></td><td class="u">${h(s.where)}</td><td title="${h(s.value)}">${h(s.value || '(empty)')}${s.canary === 'raw' ? ' <span class="sev h">unescaped</span>' : ''}</td><td class="u">${when(s.at)}</td></tr>`).join('')}</tbody></table></div>` : `<div class="empty">${lu('syringe')}<div>No tainted data has reached a sink yet.<br>Type in the shop's search box, or press <b>Try a payload</b>.</div></div>`}`;
  };
  A.tracer = () => { st.tracer = !st.tracer; D.repaint(); };
  A.trydom = () => { const t = D.tabNow(); const payload = '<img src=x onerror=alert(1)> nisli-canary'; const root = D.shopRoot(); if (root) { const inp = $('.s-search input', root); if (inp) { inp.value = payload; } } D.traceSink(t, payload); fire(t, 'GET', '/api/v2/products?q=' + encodeURIComponent(payload)); D.toast('Payload sent through ?q='); };

  // ---- Stack (tech fingerprint) ----
  V.stack = (box, t) => {
    const demo = isDemo(t);
    const tech = demo
      ? [['Frontend', [['React', '18.2.0', 'react'], ['React Router', '6.x', 'route'], ['Webpack', '5 (bundle hash)', 'boxes']]], ['Server', [['nginx', '1.18.0', 'server'], ['Express', '4.x (X-Powered-By)', 'server'], ['Node.js', '≈18 (demo)', 'server']]], ['Delivery', [['acme-cdn.test', 'images', 'globe-lock'], ['cdn-demo.test', 'fonts, scripts', 'globe-lock']]], ['Analytics', [['demo-analytics', 'beacon', 'activity'], ['demo-ads pixel', 'tracking', 'activity']]]]
      : [['Detected offline', [['Fingerprinting runs against the real page', 'in the browser', 'info']]]];
    box.innerHTML = `<div class="dv-tools"><span style="padding:0 6px;color:hsl(var(--hue) 18% 66%);font-size:12px">Detected from markup, headers and bundles — nothing is sent anywhere</span></div><div class="dv-scroll"><div class="dv-cards">${tech.map(([grp, items]) => `<section class="dv-card"><header><b>${grp}</b></header>${items.map(([n, v, ic]) => `<p style="display:flex;align-items:center;gap:8px">${lu(ic)}<b style="color:var(--vapor);font-weight:600">${h(n)}</b><span style="margin-left:auto;color:hsl(var(--hue) 16% 60%);font-family:var(--mono);font-size:11px">${h(v)}</span></p>`).join('')}</section>`).join('')}</div></div>`;
  };

  // ---- Jars (identity jars) ----
  V.jars = (box, t) => {
    const cur = jarOf(t);
    box.innerHTML = `<div class="dv-tools"><span style="padding:0 6px;color:hsl(var(--hue) 18% 66%);font-size:12px">Each jar is its own cookies + login. Great for access-control tests (IDOR).</span></div><div class="jar-grid">${JARS.map(j => `<button class="jar${cur.id === j.id ? ' on' : ''}" type="button" data-jar="${j.id}" style="--jh:${j.h}"><span class="dot">${j.uid ? h(j.name[0]) : '?'}</span><b>${h(j.name)}</b><small>${j.uid ? 'uid ' + j.uid + ' · ' + j.role : 'no session'}</small></button>`).join('')}</div>
    <div class="dv-detail"><div class="dv-tabs"><button class="dv-tab on">Try as ${h(cur.name)}</button></div><div class="dv-scroll"><div class="dv-kv"><h4>Idea</h4><div style="grid-template-columns:1fr"><span>Open the same order URL as two different jars in split view. If Alice can read Bob's order, that's a broken access control (IDOR).</span></div><h4>Quick checks</h4></div><div class="px-list">${[['/api/v2/orders/10443', "Read Bob's order (10443)"], ['/api/v2/admin/users', 'Reach the admin user list'], ['/api/v2/me', 'Who am I right now']].map(([p, l]) => `<button class="px" type="button" data-jtry="${p}"><span>${lu('crosshair')}</span><span><b>${h(l)}</b><small>${h(p)}</small></span><span class="st">GET</span></button>`).join('')}</div></div></div>`;
  };
  D.after.jars = box => box.addEventListener('click', e => {
    const j = e.target.closest('[data-jar]');
    const tryb = e.target.closest('[data-jtry]');
    const t = D.tabNow();
    if (j) { t.jar = j.dataset.jar; st.wsJar[D.wsKey()] = j.dataset.jar; t.rev++; D.N.go(t.url, 'here'); D.toast('Now browsing as ' + JARS.find(x => x.id === j.dataset.jar).name); setTimeout(() => D.repaint(), 60); D.flagTesting && D.flagTesting(); }
    else if (tryb) { fire(t, 'GET', tryb.dataset.jtry).then(r => { D.open('network'); st.sel.net = r.id; D.repaint(); D.toast(`${r.st} — ${r.st === 200 ? 'allowed' : 'blocked'} as ${jarOf(t).name}`); }); }
  });

  // ---- Proxy ----
  const PROX = [
    { id: 'direct', name: 'Direct (no proxy)', host: '', ic: 'globe-lock' },
    { id: 'burp', name: 'Burp Suite', host: '127.0.0.1:8080', ic: 'crosshair' },
    { id: 'zap', name: 'OWASP ZAP', host: '127.0.0.1:8081', ic: 'bug' },
    { id: 'tor', name: 'Tor', host: '127.0.0.1:9050', ic: 'globe-lock' },
  ];
  V.proxy = (box, t) => {
    const scope = st.proxyScope;
    const key = scope === 'tab' ? t.id : 'ws:' + D.wsKey();
    const cur = st.proxy[key] || 'direct';
    box.innerHTML = `<div class="dv-tools"><span style="padding:0 6px;color:hsl(var(--hue) 18% 70%);font-size:12px">Route this</span><span class="seg2">${[['tab', 'tab'], ['workspace', 'workspace']].map(([k, l]) => `<button class="${scope === k ? 'on' : ''}" data-pscope="${k}">${l}</button>`).join('')}</span><span style="padding:0 6px;color:hsl(var(--hue) 18% 70%);font-size:12px">through:</span></div><div class="px-list">${PROX.map(p => `<button class="px${cur === p.id ? ' on' : ''}" type="button" data-px="${p.id}"><span>${lu(p.ic)}</span><span><b>${h(p.name)}</b><small>${p.host ? h(p.host) : 'your normal connection'}</small></span><span class="st${cur === p.id && p.id !== 'direct' ? ' ok' : ''}">${cur === p.id ? (p.id === 'direct' ? 'on' : 'routing') : ''}</span></button>`).join('')}</div><div class="dv-kv"><h4>Why this is unusual</h4><div style="grid-template-columns:1fr"><span>Other browsers set one proxy for everything. Here one tab can go through Burp for testing while the rest browse normally. A tab on a proxy shows the Testing badge.</span></div></div>`;
  };
  D.after.proxy = box => box.addEventListener('click', e => {
    const s = e.target.closest('[data-pscope]'); const p = e.target.closest('[data-px]'); const t = D.tabNow();
    if (s) { st.proxyScope = s.dataset.pscope; D.repaint(); }
    else if (p) { const key = st.proxyScope === 'tab' ? t.id : 'ws:' + D.wsKey(); st.proxy[key] = p.dataset.px; D.flagTesting(); D.repaint(); D.toast(p.dataset.px === 'direct' ? 'Proxy off' : 'Routed through ' + PROX.find(x => x.id === p.dataset.px).name); }
  });

  // ---- Decoder ----
  D.decodeText = txt => { st.decIn = txt; st.decAuto = true; D.open && (st.view === 'decoder') ? D.repaint() : null; };
  function detect(s) {
    s = s.trim();
    if (/^[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+$/.test(s)) return 'jwt';
    if (/^%[0-9A-Fa-f]{2}/.test(s) || /%[0-9A-Fa-f]{2}/.test(s)) return 'url';
    if (/^[0-9a-fA-F]+$/.test(s) && s.length % 2 === 0 && s.length >= 4) return 'hex';
    if (/^[A-Za-z0-9+/_-]+={0,2}$/.test(s) && s.length % 4 === 0) return 'base64';
    return 'base64';
  }
  function dec(op, s) {
    try {
      if (op === 'base64') return decodeURIComponent(escape(atob(s.replace(/-/g, '+').replace(/_/g, '/'))));
      if (op === 'url') return decodeURIComponent(s);
      if (op === 'hex') return s.replace(/\s+/g, '').match(/.{1,2}/g).map(b => String.fromCharCode(parseInt(b, 16))).join('');
      if (op === 'jwt') { const [hd, pl] = s.split('.'); const j = x => JSON.stringify(JSON.parse(decodeURIComponent(escape(atob(x.replace(/-/g, '+').replace(/_/g, '/'))))), null, 2); return `header\n${j(hd)}\n\npayload\n${j(pl)}\n\nsignature\n${s.split('.')[2]} (not verified)`; }
    } catch (e) { return null; }
    return null;
  }
  const OPS = [['base64', 'Base64'], ['url', 'URL'], ['hex', 'Hex'], ['jwt', 'JWT'], ['sha256', 'SHA-256'], ['enc64', 'To Base64']];
  V.decoder = box => {
    const input = st.decIn || '';
    const guess = input ? detect(input) : '';
    box.innerHTML = `<textarea class="dec-in" data-keep="decin" placeholder="Paste or select any token, hash or string" spellcheck="false">${h(input)}</textarea><div class="dec-guess">${input ? `${lu('sparkle')} Looks like <b style="color:var(--accent);margin:0 4px">${guess.toUpperCase()}</b>` : 'Tip: select text anywhere in Nisli and choose Decode.'}</div><div class="dec-ops">${OPS.map(([k, l]) => `<button class="dv-chip" data-dec="${k}">${l}</button>`).join('')}</div><div class="dv-scroll" data-steps></div>`;
  };
  D.after.decoder = box => {
    const inp = $('[data-keep="decin"]', box);
    const steps = $('[data-steps]', box);
    const run = op => {
      let out;
      if (op === 'enc64') out = { ok: true, v: btoa(unescape(encodeURIComponent(inp.value))) };
      else if (op === 'sha256') { crypto.subtle.digest('SHA-256', new TextEncoder().encode(inp.value)).then(b => render({ ok: true, v: [...new Uint8Array(b)].map(x => x.toString(16).padStart(2, '0')).join('') }, op)); return; }
      else { const v = dec(op, inp.value.trim()); out = v == null ? { ok: false, v: 'Could not decode as ' + op } : { ok: true, v }; }
      render(out, op);
    };
    const render = (out, op) => {
      const el = document.createElement('div');
      el.className = 'dec-step' + (out.ok ? '' : ' bad');
      el.innerHTML = `<header>${lu(out.ok ? 'circle-check' : 'circle-alert')}<b>${(OPS.find(o => o[0] === op) || [,op])[1]}</b><button class="dv-b" type="button" data-cp>${lu('copy')}</button></header><pre>${h(out.v)}</pre>`;
      el.querySelector('[data-cp]').addEventListener('click', () => D.copy(out.v, 'Result'));
      steps.prepend(el);
    };
    if (inp) inp.addEventListener('input', () => (st.decIn = inp.value));
    box.addEventListener('click', e => { const b = e.target.closest('[data-dec]'); if (b) run(b.dataset.dec); });
    if (st.decAuto && inp && inp.value.trim()) { st.decAuto = false; run(detect(inp.value)); }
  };

  // ---- Notes ----
  V.notes = box => {
    box.innerHTML = `<div class="dv-tools"><span style="padding:0 6px;color:hsl(var(--hue) 18% 66%);font-size:12px">${st.notes.length} pinned finding${st.notes.length === 1 ? '' : 's'}</span><span style="flex:1"></span><button class="dv-b" type="button" data-dv="notemd" title="Export as Markdown">${lu('file-down')}Export</button>${st.notes.length ? `<button class="dv-b" type="button" data-dv="noteclear">${lu('trash')}</button>` : ''}</div>${st.notes.length ? `<div class="dv-scroll"><div class="dv-cards">${st.notes.map(n => `<div class="note-item" data-note="${n.id}">${sev(n.sev || 'i')}<div><b>${h(n.title)}</b>${n.cat ? `<div style="color:hsl(var(--hue) 16% 56%);font-size:11px;margin-top:2px">${h(n.cat)} · ${h(n.host)}</div>` : ''}${n.detail ? `<div style="color:hsl(var(--hue) 18% 74%);font-family:var(--mono);font-size:11px;margin-top:4px;overflow-wrap:anywhere">${h(n.detail)}</div>` : ''}<textarea data-noteedit="${n.id}" placeholder="Add a note…" spellcheck="false">${h(n.note || '')}</textarea></div><button class="dv-b" type="button" data-notedel="${n.id}">${lu('trash')}</button></div>`).join('')}</div></div>` : `<div class="empty">${lu('notebook-pen')}<div>Pin findings here from any panel.<br>The pin button (${'📌'.replace('📌', '')}) appears on requests, secrets and X-ray cards.</div></div>`}`;
  };
  D.after.notes = box => {
    box.addEventListener('click', e => { const d = e.target.closest('[data-notedel]'); if (d) { st.notes = st.notes.filter(n => n.id != d.dataset.notedel); D.repaint(); } });
    box.addEventListener('input', e => { const t = e.target.closest('[data-noteedit]'); if (t) { const n = st.notes.find(x => x.id == t.dataset.noteedit); if (n) n.note = t.value; } });
  };
  A.noteclear = () => { st.notes = []; D.repaint(); };
  A.notemd = () => {
    const by = {};
    st.notes.forEach(n => (by[n.host] = by[n.host] || []).push(n));
    const md = `# Nisli findings\n\n` + Object.entries(by).map(([host, ns]) => `## ${host}\n\n` + ns.map(n => `- **[${(n.sev || 'i').toUpperCase()}] ${n.title}**${n.cat ? ` _(${n.cat})_` : ''}\n` + (n.detail ? `  - ${n.detail}\n` : '') + (n.note ? `  - note: ${n.note}\n` : '')).join('')).join('\n');
    D.copy(md, 'Markdown report');
    D.toast('Markdown report copied');
  };

  // generic chip/toggle wiring for all views
  D.dev.addEventListener('click', e => {
    const nf = e.target.closest('[data-nf]'); if (nf) { st.netFilter = nf.dataset.nf; D.repaint(); }
    const nt = e.target.closest('[data-nt]'); if (nt) { st.netTab = nt.dataset.nt; D.repaint(); }
    const net = e.target.closest('tr[data-net]'); if (net) { st.sel.net = st.sel.net === Number(net.dataset.net) ? null : Number(net.dataset.net); D.repaint(); }
    const sk = e.target.closest('[data-sk]'); if (sk) { st.storeKind = sk.dataset.sk; D.repaint(); }
    const xc = e.target.closest('[data-xc]'); if (xc) { st.xrayCat = xc.dataset.xc; D.repaint(); }
    const cl = e.target.closest('[data-cl]'); if (cl) { st.conLvl = cl.dataset.cl; D.repaint(); }
    const tp = e.target.closest('[data-tap]'); if (tp) { st.tapCh = tp.dataset.tap; st.tapSel = null; D.repaint(); }
    const fl = e.target.closest('[data-file]'); if (fl) { st.srcFile = fl.dataset.file; D.repaint(); }
  });
  D.dev.addEventListener('input', e => {
    const nq = e.target.closest('[data-keep="netq"]'); if (nq) { st.netQ = nq.value; clearTimeout(st._nqT); st._nqT = setTimeout(() => D.repaint(), 120); }
    const cq = e.target.closest('[data-keep="conq"]'); if (cq) { st.conQ = cq.value; clearTimeout(st._cqT); st._cqT = setTimeout(() => D.repaint(), 120); }
  });
})();
