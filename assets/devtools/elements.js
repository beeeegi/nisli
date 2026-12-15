(() => {
  'use strict';
  const { st, h, lu, $, $$, views: V, acts: A } = D;
  const VOID = new Set(['area', 'base', 'br', 'col', 'embed', 'hr', 'img', 'input', 'link', 'meta', 'source', 'track', 'wbr']);
  const INHERIT = /^(color|cursor|direction|font|letter-spacing|line-height|list-style|quotes|tab-size|text-align|text-indent|text-shadow|text-transform|visibility|white-space|word-spacing|word-break|overflow-wrap|-webkit-text)/;
  const HL = {
    showInfo: true,
    showStyles: true,
    showAccessibilityInfo: true,
    contentColor: { r: 111, g: 168, b: 220, a: 0.66 },
    paddingColor: { r: 147, g: 196, b: 125, a: 0.55 },
    borderColor: { r: 255, g: 229, b: 153, a: 0.66 },
    marginColor: { r: 246, g: 178, b: 107, a: 0.66 },
  };
  const LONG = {
    gap: x => x === 'row-gap' || x === 'column-gap',
    inset: x => ['top', 'right', 'bottom', 'left'].includes(x),
    flex: x => ['flex-grow', 'flex-shrink', 'flex-basis'].includes(x),
    'place-items': x => x === 'align-items' || x === 'justify-items',
    'place-content': x => x === 'align-content' || x === 'justify-content',
    font: x => x.startsWith('font-') || x === 'line-height',
    border: x => /^border-(top|right|bottom|left)-(width|style|color)$|^border-image-/.test(x),
    'border-radius': x => /^border-(top|bottom)-(left|right)-radius$/.test(x),
    'border-width': x => /^border-(top|right|bottom|left)-width$/.test(x),
    'border-color': x => /^border-(top|right|bottom|left)-color$/.test(x),
    'border-style': x => /^border-(top|right|bottom|left)-style$/.test(x),
    overflow: x => x === 'overflow-x' || x === 'overflow-y',
  };
  const longsOf = name => {
    const f = LONG[name] || (x => x.startsWith(name + '-'));
    return f;
  };
  const E = { nodes: new Map(), doc: null, open: new Set(), sel: null, hits: [], hit: 0, find: '', searchId: null, side: 'styles', sf: '', cf: '', all: false, cls: false, hov: false, forced: new Map(), side_: null, shown: null, hideSheet: null, bps: new Map(), grid: new Set(), flex: new Set() };
  D.E = E;

  function add(n, parentId) {
    n.parentId = parentId;
    E.nodes.set(n.nodeId, n);
    (n.children || []).forEach(c => add(c, n.nodeId));
    (n.shadowRoots || []).forEach(c => add(c, n.nodeId));
    if (n.contentDocument) add(n.contentDocument, n.nodeId);
    if (n.templateContent) add(n.templateContent, n.nodeId);
  }
  function drop(id) {
    const n = E.nodes.get(id);
    if (!n) return;
    [...(n.children || []), ...(n.shadowRoots || []), n.contentDocument, n.templateContent].filter(Boolean).forEach(c => drop(c.nodeId));
    E.nodes.delete(id);
    flash.delete(id);
  }
  const kids = n => [...(n.shadowRoots || []), ...(n.templateContent ? [n.templateContent] : []), ...(n.contentDocument ? [n.contentDocument] : []), ...(n.children || [])];
  const attrs = n => {
    const a = n.attributes || [];
    const out = [];
    for (let i = 0; i < a.length; i += 2) out.push([a[i], a[i + 1]]);
    return out;
  };
  const attr = (n, k) => {
    const a = n.attributes || [];
    for (let i = 0; i < a.length; i += 2) if (a[i] === k) return a[i + 1];
    return null;
  };
  const isText = n => n.nodeType === 3;
  const visible = c => !(isText(c) && !c.nodeValue.trim());
  const textOf = n => (n.nodeValue || '').replace(/\s+/g, ' ').trim();
  const sel = () => (E.sel != null ? E.nodes.get(E.sel) : null);

  async function load() {
    E.nodes.clear();
    E.doc = null;
    const r = await CDP.try('DOM.getDocument', { depth: 3, pierce: false });
    if (!r) return;
    E.doc = r.root;
    add(r.root, 0);
    if (!E.open.size) {
      E.open.add(r.root.nodeId);
      const html = (r.root.children || []).find(c => c.nodeType === 1);
      if (html) {
        E.open.add(html.nodeId);
        const body = (html.children || []).find(c => c.localName === 'body');
        if (body) {
          E.open.add(body.nodeId);
          if (E.sel == null || !E.nodes.has(E.sel)) select(body.nodeId, true);
        }
      }
    }
    if (E.sel != null && !E.nodes.has(E.sel)) E.sel = null;
    D.soon('elements');
  }
  async function want(id) {
    const n = E.nodes.get(id);
    if (!n || n.children || !n.childNodeCount) return;
    await CDP.try('DOM.requestChildNodes', { nodeId: id, depth: 2 });
  }

  CDP.on('DOM.documentUpdated', () => {
    E.open.clear();
    E.sel = null;
    E.side_ = null;
    E.hits = [];
    E.forced.clear();
    E.hideSheet = null;
    E.bps.clear();
    E.grid.clear();
    E.flex.clear();
    D.testing(':hov', false);
    load();
  });
  CDP.on('DOM.setChildNodes', p => {
    const parent = E.nodes.get(p.parentId);
    if (!parent) return;
    (parent.children || []).forEach(c => drop(c.nodeId));
    parent.children = p.nodes;
    p.nodes.forEach(c => add(c, p.parentId));
    D.soon('elements');
  });
  CDP.on('DOM.childNodeInserted', p => {
    const parent = E.nodes.get(p.parentNodeId);
    if (!parent) return;
    if (!parent.children) {
      parent.childNodeCount = (parent.childNodeCount || 0) + 1;
      return D.soon('elements');
    }
    const i = p.previousNodeId ? parent.children.findIndex(c => c.nodeId === p.previousNodeId) + 1 : 0;
    parent.children.splice(i, 0, p.node);
    parent.childNodeCount = parent.children.length;
    add(p.node, parent.nodeId);
    if (st.view === 'elements') flash.add(p.node.nodeId);
    D.soon('elements');
  });
  CDP.on('DOM.childNodeRemoved', p => {
    const parent = E.nodes.get(p.parentNodeId);
    if (parent && parent.children) {
      parent.children = parent.children.filter(c => c.nodeId !== p.nodeId);
      parent.childNodeCount = parent.children.length;
    }
    drop(p.nodeId);
    if (E.sel === p.nodeId) E.sel = parent ? parent.nodeId : null;
    D.soon('elements');
  });
  CDP.on('DOM.childNodeCountUpdated', p => {
    const n = E.nodes.get(p.nodeId);
    if (n) n.childNodeCount = p.childNodeCount;
    D.soon('elements');
  });
  const setAttr = (n, k, v) => {
    const a = n.attributes || (n.attributes = []);
    for (let i = 0; i < a.length; i += 2)
      if (a[i] === k) {
        if (v == null) a.splice(i, 2);
        else a[i + 1] = v;
        return;
      }
    if (v != null) a.push(k, v);
  };
  const flash = new Set();
  CDP.on('DOM.attributeModified', p => {
    const n = E.nodes.get(p.nodeId);
    if (!n) return;
    setAttr(n, p.name, p.value);
    if (st.view === 'elements') flash.add(p.nodeId);
    if (p.nodeId === E.sel) stale();
    D.soon('elements');
  });
  CDP.on('DOM.attributeRemoved', p => {
    const n = E.nodes.get(p.nodeId);
    if (!n) return;
    setAttr(n, p.name, null);
    if (p.nodeId === E.sel) stale();
    D.soon('elements');
  });
  CDP.on('DOM.characterDataModified', p => {
    const n = E.nodes.get(p.nodeId);
    if (n) n.nodeValue = p.characterData;
    D.soon('elements');
  });
  CDP.on('DOM.shadowRootPushed', p => {
    const n = E.nodes.get(p.hostId);
    if (!n) return;
    n.shadowRoots = [...(n.shadowRoots || []), p.root];
    add(p.root, p.hostId);
    D.soon('elements');
  });
  CDP.on('CSS.styleSheetChanged', () => stale());
  CDP.on('CSS.mediaQueryResultChanged', () => stale());
  let staleT = 0;
  function stale() {
    clearTimeout(staleT);
    staleT = setTimeout(() => E.sel != null && side(E.sel, true), 80);
  }

  D.resets.push(() => {
    E.nodes.clear();
    E.doc = null;
    E.open.clear();
    E.sel = null;
    E.side_ = null;
    E.hits = [];
    E.find = '';
    E.forced.clear();
    E.hideSheet = null;
    E.bps.clear();
    E.grid.clear();
    E.flex.clear();
    D.picking = false;
  });
  D.inits.push(async () => {
    await Promise.all([CDP.try('DOM.enable'), CDP.try('CSS.enable'), CDP.try('Overlay.enable')]);
    await load();
  });

  function flags(n) {
    const out = [];
    const tag = n.localName;
    const on = attrs(n).filter(([k]) => /^on/i.test(k)).map(([k]) => k);
    if (on.length) out.push(['inline handler', `${on.join(', ')} runs inline script, which a strict CSP blocks`]);
    if (tag === 'input' && attr(n, 'type') === 'hidden' && attr(n, 'value')) out.push(['hidden field', `name="${attr(n, 'name') || ''}" is sent with the form. Anyone can change it, so the server must not trust it`]);
    if (tag === 'input' && attr(n, 'type') === 'password' && attr(n, 'autocomplete') === 'off') out.push(['autocomplete=off', 'Stops password managers from filling this field']);
    if (tag === 'a' && attr(n, 'target') === '_blank' && !/noopener|noreferrer/.test(attr(n, 'rel') || '')) out.push(['no noopener', 'The opened page can reach back through window.opener']);
    if (/^\s*javascript:/i.test(attr(n, 'href') || '')) out.push(['javascript: url', 'Script inside a link']);
    if (tag === 'iframe') out.push(['iframe', attr(n, 'sandbox') == null ? 'Not sandboxed' : 'Sandboxed']);
    if (tag === 'form' && (attr(n, 'method') || '').toLowerCase() === 'post' && /^http:/i.test(attr(n, 'action') || '')) out.push(['posts over http', 'Form data travels unencrypted']);
    if (tag === 'script' && attr(n, 'src') && /^https?:/i.test(attr(n, 'src')) && D.hostOf(attr(n, 'src')) !== D.hostOf(st.target.url) && attr(n, 'integrity') == null) out.push(['no SRI', 'Third-party script without an integrity hash']);
    return out;
  }
  function attrHTML([k, v]) {
    const short = v.length > 80 ? v.slice(0, 80) + '…' : v;
    const warn = /^on/i.test(k) ? ' warn' : '';
    const link = /^(href|src|action|formaction|srcset|poster|data)$/.test(k) ? ' link' : '';
    return ` <span class="ea${warn}" data-ea="${h(k)}">${h(k)}</span>${v !== '' ? `<span class="et">=</span><span class="ev${link}${warn}" data-ea="${h(k)}">"${h(short)}"</span>` : ''}`;
  }
  const openTag = n => `<span class="et">&lt;<span class="en">${h(n.localName || n.nodeName.toLowerCase())}</span></span>${attrs(n).map(attrHTML).join('')}<span class="et">&gt;</span>`;
  const closeTag = n => `<span class="et">&lt;/<span class="en">${h(n.localName || n.nodeName.toLowerCase())}</span>&gt;</span>`;
  function rowsOf(n, d, out) {
    const id = n.nodeId;
    if (n.nodeType === 9) {
      if (n.parentId) {
        const open = E.open.has(id);
        out.push(`<div class="el-row${open ? ' open' : ''}${E.sel === id ? ' sel' : ''}" data-id="${id}" style="--d:${d}"><span class="tw">${lu('chevron-right')}</span><span class="txt"><span class="ec">#document</span>${n.documentURL ? ` <span class="ec">(${h(n.documentURL.slice(0, 80))})</span>` : ''}</span></div>`);
        if (!open) return;
        kids(n).filter(visible).forEach(c => rowsOf(c, d + 1, out));
        return;
      }
      kids(n).filter(visible).forEach(c => rowsOf(c, d, out));
      return;
    }
    if (n.nodeType === 10) return out.push(`<div class="el-row tx" style="--d:${d}"><span class="tw leaf"></span><span class="txt"><span class="ec">&lt;!DOCTYPE ${h(n.nodeName)}&gt;</span></span></div>`);
    if (n.nodeType === 8) return out.push(`<div class="el-row tx" data-id="${id}" style="--d:${d}"><span class="tw leaf"></span><span class="txt"><span class="ec">&lt;!--${h((n.nodeValue || '').trim().slice(0, 120))}--&gt;</span></span></div>`);
    if (n.nodeType === 3) return out.push(`<div class="el-row tx" data-id="${id}" data-text="${id}" style="--d:${d}"><span class="tw leaf"></span><span class="txt"><span class="ex">"${h(textOf(n).slice(0, 400))}"</span></span></div>`);
    if (n.nodeType === 11) {
      const open = E.open.has(id);
      out.push(`<div class="el-row${open ? ' open' : ''}${E.sel === id ? ' sel' : ''}" data-id="${id}" style="--d:${d}"><span class="tw">${lu('chevron-right')}</span><span class="txt"><span class="ec">#shadow-root${n.shadowRootType ? ` (${h(n.shadowRootType)})` : ''}</span></span></div>`);
      if (open) kids(n).filter(visible).forEach(c => rowsOf(c, d + 1, out));
      return;
    }
    if (n.nodeType !== 1) return;
    const name = n.localName;
    const all = kids(n).filter(visible);
    const onlyText = n.children && all.length === 1 && isText(all[0]) && textOf(all[0]).length <= 80 && !n.shadowRoots && !n.contentDocument;
    const has = all.length > 0 || (!n.children && n.childNodeCount > 0) || !!n.contentDocument;
    const leaf = !has || onlyText || VOID.has(name);
    const open = !leaf && E.open.has(id);
    const isSel = E.sel === id;
    const hit = E.hits[E.hit] === id ? ' hit' : E.hits.includes(id) ? ' match' : '';
    const fl = flash.has(id) ? ' flash' : '';
    let body = openTag(n);
    if (onlyText) body += `<span class="ex">${h(textOf(all[0]))}</span>${closeTag(n)}`;
    else if (!VOID.has(name) && !has) body += closeTag(n);
    else if (!VOID.has(name) && !open) body += `<span class="ell">…</span>${closeTag(n)}`;
    const bp = E.bps.has(id) ? `<span class="el-flag" title="DOM breakpoint">break on ${h([...E.bps.get(id)].join(', '))}</span>` : '';
    const hidden = attr(n, 'class') && /\b__nisli-hide\b/.test(attr(n, 'class')) ? ' gone' : '';
    out.push(`<div class="el-row${open ? ' open' : ''}${isSel ? ' sel' : ''}${hit}${fl}${hidden}" data-id="${id}" style="--d:${d}"><span class="tw${leaf ? ' leaf' : ''}">${lu('chevron-right')}</span><span class="txt">${body}</span>${flags(n).map(f => `<span class="el-flag" title="${h(f[1])}">${h(f[0])}</span>`).join('')}${bp}${isSel ? '<span class="eq">== $0</span>' : ''}</div>`);
    if (!open) return;
    if (!n.children && n.childNodeCount) {
      out.push(`<div class="el-row tx" style="--d:${d + 1}"><span class="tw leaf"></span><span class="txt"><span class="ec">loading…</span></span></div>`);
      want(id);
    }
    all.forEach(c => rowsOf(c, d + 1, out));
    out.push(`<div class="el-row end" data-close="${id}" style="--d:${d}"><span class="tw leaf"></span><span class="txt">${closeTag(n)}</span></div>`);
  }

  const label = n =>
    n.nodeType === 1
      ? `<span class="en">${h(n.localName)}</span>${attr(n, 'id') ? `<span class="ci">#${h(attr(n, 'id'))}</span>` : ''}${(attr(n, 'class') || '').split(/\s+/).filter(c => c && c !== '__nisli-hide').slice(0, 2).map(c => `<span class="cc">.${h(c)}</span>`).join('')}`
      : `<span class="ec">${h(n.nodeType === 11 ? '#shadow-root' : n.nodeName.toLowerCase())}</span>`;
  D.nodeLabel = id => {
    const n = E.nodes.get(id);
    return n ? label(n) : '';
  };
  function chain(n) {
    const list = [];
    for (let p = n; p && p.nodeType !== 9; p = E.nodes.get(p.parentId)) list.unshift(p);
    return list;
  }
  const crumbs = n => `<div class="el-crumbs">${chain(n).map(p => `<button type="button" data-crumb="${p.nodeId}"${p === n ? ' class="on"' : ''}>${label(p)}</button>`).join('<i>›</i>')}</div>`;
  function reveal(id) {
    for (let p = E.nodes.get(E.nodes.get(id) ? E.nodes.get(id).parentId : 0); p; p = E.nodes.get(p.parentId)) E.open.add(p.nodeId);
  }

  function select(id, quiet) {
    if (!E.nodes.has(id)) return;
    E.sel = id;
    CDP.try('DOM.setInspectedNode', { nodeId: id });
    side(id);
    if (!quiet) D.soon('elements');
  }
  D.selectNode = id => {
    reveal(id);
    select(id);
    D.open('elements');
  };

  async function side(id, again) {
    const n = E.nodes.get(id);
    if (!n || n.nodeType !== 1) {
      E.side_ = { id };
      return D.soon('elements');
    }
    if (!again) E.side_ = { id, loading: true };
    const [m, c, b] = await Promise.all([CDP.try('CSS.getMatchedStylesForNode', { nodeId: id }), CDP.try('CSS.getComputedStyleForNode', { nodeId: id }), CDP.try('DOM.getBoxModel', { nodeId: id })]);
    if (E.sel !== id) return;
    E.side_ = { id, m, computed: c ? c.computedStyle : [], box: b ? b.model : null, ev: E.side_ && E.side_.id === id ? E.side_.ev : null };
    if (E.side === 'events') listeners(id);
    D.soon('elements');
  }

  const sheets = new Map();
  CDP.on('CSS.styleSheetAdded', p => sheets.set(p.header.styleSheetId, p.header));
  CDP.on('CSS.styleSheetRemoved', p => sheets.delete(p.styleSheetId));
  D.resets.push(() => sheets.clear());
  D.sheets = sheets;
  function srcOf(rule) {
    if (rule.origin === 'user-agent') return 'user agent';
    if (rule.origin === 'injected') return 'injected';
    if (rule.origin === 'inspector') return 'inspector';
    const sh = sheets.get(rule.styleSheetId);
    const r = rule.style && rule.style.range;
    if (!sh) return '';
    if (sh.isInline) return `${D.hostOf(sh.sourceURL) ? 'inline' : 'style'}${r ? ':' + (r.startLine + 1) : ''}`;
    const file = (sh.sourceURL || '').split('?')[0].split('/').pop() || sh.sourceURL;
    return `${file}${r ? ':' + (r.startLine + 1) : ''}`;
  }

  function shown(style, ua) {
    return (style.cssProperties || []).filter(p => (ua ? !p.implicit && p.value !== '' : !!p.range) || (!style.range && !p.implicit && p.value !== ''));
  }
  function cascade() {
    const s = E.side_;
    if (!s || !s.m) return null;
    const m = s.m;
    const blocks = [];
    const mk = (kind, style, rule, matching, node) => {
      const ua = rule && rule.origin === 'user-agent';
      return { kind, style, rule, matching, node, ua, decls: shown(style, ua || kind === 'attr').map(p => ({ p, name: p.name, value: p.value, imp: !!p.important, off: !!p.disabled, ok: p.parsedOk !== false })) };
    };
    if (m.inlineStyle) blocks.push(mk('inline', m.inlineStyle, null, null, E.sel));
    for (let i = (m.matchedCSSRules || []).length - 1; i >= 0; i--) {
      const r = m.matchedCSSRules[i];
      blocks.push(mk('rule', r.rule.style, r.rule, r.matchingSelectors, E.sel));
    }
    if (m.attributesStyle) blocks.push(mk('attr', m.attributesStyle, null, null, E.sel));
    const won = new Map();
    const mark = (b, only) => {
      const ds = b.decls.slice().reverse();
      ds.forEach(d => {
        if (d.off || !d.ok) return;
        if (only && !INHERIT.test(d.name)) return (d.skip = true);
        const own = longsOf(d.name);
        const longs = (b.style.cssProperties || []).filter(p => p.implicit && own(p.name)).map(p => p.name);
        const names = longs.length ? longs : [d.name];
        const beaten = names.every(x => won.has(x) && (won.get(x).imp || !d.imp));
        d.dead = beaten;
        if (!beaten)
          names.forEach(x => {
            const w = won.get(x);
            if (!w || (d.imp && !w.imp)) {
              if (w && w.d && w.d !== d) w.d.dead = true;
              won.set(x, { imp: d.imp, b, d });
            }
          });
      });
    };
    blocks.forEach(b => mark(b, false));
    const inherited = [];
    let p = E.nodes.get(E.nodes.get(E.sel).parentId);
    (m.inherited || []).forEach(entry => {
      while (p && p.nodeType !== 1) p = E.nodes.get(p.parentId);
      const list = [];
      if (entry.inlineStyle) list.push(mk('inline', entry.inlineStyle, null, null, p && p.nodeId));
      for (let i = (entry.matchedCSSRules || []).length - 1; i >= 0; i--) {
        const r = entry.matchedCSSRules[i];
        list.push(mk('rule', r.rule.style, r.rule, r.matchingSelectors, p && p.nodeId));
      }
      list.forEach(b => mark(b, true));
      const keep = list.map(b => ({ ...b, decls: b.decls.filter(d => !d.skip) })).filter(b => b.decls.length);
      if (keep.length) inherited.push({ node: p, blocks: keep });
      p = p && E.nodes.get(p.parentId);
    });
    return { blocks, inherited, won };
  }

  function valueHTML(v) {
    v = String(v);
    const num = s =>
      s
        .split(/(-?\d*\.?\d+(?:px|em|rem|%|s|ms|deg|fr|vh|vw|ch|ex|vmin|vmax)?)/)
        .map((x, i) => (i % 2 ? `<span class="nm">${h(x)}</span>` : h(x)))
        .join('');
    const re = /#[0-9a-f]{3,8}\b|rgba?\([^)]*\)|hsla?\([^)]*\)|oklch\([^)]*\)|color-mix\([^)]*\)/gi;
    let out = '';
    let last = 0;
    let m;
    while ((m = re.exec(v))) {
      out += num(v.slice(last, m.index)) + `<i class="csw" style="--c:${h(m[0])}"></i>${h(m[0])}`;
      last = m.index + m[0].length;
    }
    return out + num(v.slice(last));
  }
  function selHTML(b) {
    if (b.kind === 'inline') return '<span class="sl">element.style</span>';
    if (b.kind === 'attr') return '<span class="sl miss">attributes style</span>';
    const list = b.rule.selectorList.selectors;
    const hit = new Set(b.matching || []);
    return list.map((s, i) => `<span class="${hit.has(i) ? 'sl' : 'sl miss'}">${h(s.text)}</span>`).join('<span class="sl miss">, </span>');
  }
  function blockHTML(b, key) {
    const f = E.sf.toLowerCase();
    const decls = b.decls.filter(d => !f || d.name.includes(f) || String(d.value).toLowerCase().includes(f));
    if (f && !decls.length) return '';
    if (key !== 'own:0' && !decls.length) return '';
    const src = b.rule ? srcOf(b.rule) : '';
    const media = b.rule && b.rule.media && b.rule.media.length ? `<div class="el-media">@media ${h(b.rule.media.map(x => x.text).join(', '))}</div>` : '';
    const editable = b.style.styleSheetId && !b.ua;
    return `<section class="el-rule${b.ua ? ' ua' : ''}" data-block="${key}">${media}<header><span class="sel">${selHTML(b)}<span class="br"> {</span></span>${src ? `<button type="button" class="src" data-elsrc="${key}" title="${h(src)}">${h(src)}</button>` : ''}</header>${decls
      .map((d, i) => `<div class="dc${d.dead ? ' dead' : ''}${d.off ? ' off' : ''}${d.ok ? '' : ' bad'}">${editable ? `<input type="checkbox" class="ck" data-elck="${key}|${b.decls.indexOf(d)}"${d.off ? '' : ' checked'} title="Turn this declaration ${d.off ? 'on' : 'off'}">` : ''}<span class="pn">${h(d.name)}</span><span class="pc">: </span><span class="pv"${editable ? ` data-elval="${key}|${b.decls.indexOf(d)}" title="Click to edit. Arrow keys nudge numbers"` : ''}>${valueHTML(d.value)}${d.imp ? ' <b class="imp">!important</b>' : ''}</span><span class="pc">;</span>${d.ok ? '' : `<span class="warn-i" title="Invalid property value">${lu('triangle-alert')}</span>`}</div>`)
      .join('')}<footer>}</footer></section>`;
  }
  let CAS = null;
  function stylesPane(n) {
    const s = E.side_;
    if (!s || s.loading || !s.m) return '<div class="scan-note">Loading styles…</div>';
    CAS = cascade();
    const own = CAS.blocks.map((b, i) => blockHTML(b, 'own:' + i)).join('');
    const inh = CAS.inherited
      .map((g, gi) => {
        const html = g.blocks.map((b, i) => blockHTML(b, `inh${gi}:${i}`)).join('');
        return html && g.node ? `<div class="el-inh">Inherited from <button type="button" data-crumb="${g.node.nodeId}">${label(g.node)}</button></div>${html}` : '';
      })
      .join('');
    const classes = (attr(n, 'class') || '').split(/\s+/).filter(c => c && c !== '__nisli-hide');
    const offCls = E.offCls && E.offCls.id === n.nodeId ? E.offCls.list : [];
    const cls = E.cls ? `<div class="el-cls">${classes.map(c => `<label><input type="checkbox" checked data-elcls="${h(c)}">.${h(c)}</label>`).join('')}${offCls.map(c => `<label class="off"><input type="checkbox" data-elcls="${h(c)}">.${h(c)}</label>`).join('')}<input class="dv-in" data-keep="elnewcls" placeholder="Add class, Enter" spellcheck="false"></div>` : '';
    const forced = E.forced.get(n.nodeId) || [];
    const hov = E.hov ? `<div class="el-cls">${['hover', 'active', 'focus', 'focus-visible', 'focus-within', 'visited', 'target'].map(x => `<label${forced.includes(x) ? '' : ' class="off"'}><input type="checkbox" data-elhov="${x}"${forced.includes(x) ? ' checked' : ''}>:${x}</label>`).join('')}</div>` : '';
    return `<div class="el-bar"><input class="dv-in" data-keep="elsf" placeholder="Filter styles" value="${h(E.sf)}" spellcheck="false"><button type="button" class="dv-b${E.hov || forced.length ? ' on' : ''}" data-dv="elhov" title="Force element state">:hov</button><button type="button" class="dv-b${E.cls ? ' on' : ''}" data-dv="elcls" title="Turn classes on and off">.cls</button><button type="button" class="dv-b" data-dv="eladd" title="Add an inline style">${lu('plus')}</button></div>${hov}${cls}<div class="el-rules">${own}${inh}</div>`;
  }
  const COMMON = ['display', 'position', 'box-sizing', 'width', 'height', 'margin-top', 'margin-right', 'margin-bottom', 'margin-left', 'padding-top', 'padding-right', 'padding-bottom', 'padding-left', 'border-top-width', 'border-top-left-radius', 'color', 'background-color', 'background-image', 'font-family', 'font-size', 'font-weight', 'line-height', 'letter-spacing', 'text-align', 'opacity', 'z-index', 'overflow-x', 'overflow-y', 'flex-direction', 'justify-content', 'align-items', 'gap', 'grid-template-columns', 'cursor', 'visibility', 'transform', 'pointer-events'];
  function computedPane() {
    const s = E.side_;
    if (!s || s.loading) return '<div class="scan-note">Loading…</div>';
    const map = new Map((s.computed || []).map(x => [x.name, x.value]));
    const f = E.cf.toLowerCase();
    const names = E.all || f ? [...map.keys()].filter(p => !p.startsWith('--')).sort() : COMMON.filter(p => map.has(p));
    const cas = CAS || cascade();
    const rows = names
      .filter(p => !f || p.includes(f) || String(map.get(p)).toLowerCase().includes(f))
      .map(p => {
        const w = cas && cas.won.get(p);
        const src = w ? (w.b.rule ? `<span class="src" title="${h(w.b.rule.selectorList.text)}">${h(srcOf(w.b.rule))}</span>` : '<span class="src">element.style</span>') : '';
        return `<div class="cp${w ? ' set' : ''}"><span class="pn">${h(p)}</span><span class="pv">${valueHTML(map.get(p))}</span>${src}</div>`;
      })
      .join('');
    return `<div class="el-bar"><input class="dv-in" data-keep="elcf" placeholder="Filter properties" value="${h(E.cf)}" spellcheck="false"><label class="el-tog"><input type="checkbox" data-dv="elall"${E.all ? ' checked' : ''}>All</label></div><div class="el-comp">${rows || '<div class="empty">No matching properties.</div>'}</div>`;
  }
  function layoutPane(n) {
    const s = E.side_;
    if (!s || s.loading) return '<div class="scan-note">Loading…</div>';
    const map = new Map((s.computed || []).map(x => [x.name, x.value]));
    const b = s.box;
    const side = (o, i) => {
      if (!o || !i) return ['–', '–', '–', '–'];
      const v = [i[1] - o[1], o[2] - i[2], o[5] - i[5], i[0] - o[0]];
      return v.map(x => (Math.abs(x) < 0.05 ? '–' : +x.toFixed(1)));
    };
    const ring = (cls, lab, v, inner) => `<div class="bx ${cls}"><small>${lab}</small><span class="t">${v[0]}</span><span class="r">${v[1]}</span><span class="b">${v[2]}</span><span class="l">${v[3]}</span>${inner}</div>`;
    const kv = list => list.filter(([, v]) => v && !['normal', 'none', 'auto', '0px', 'static', 'visible', 'nowrap', 'row', 'stretch'].includes(v)).map(([k, v]) => `<div class="cp"><span class="pn">${k}</span><span class="pv">${valueHTML(v)}</span></div>`).join('');
    const disp = map.get('display') || '';
    const parent = E.nodes.get(n.parentId);
    const box = b
      ? `<div class="el-box">${ring('mg', 'margin', side(b.margin, b.border), ring('bd', 'border', side(b.border, b.padding), ring('pd', 'padding', side(b.padding, b.content), `<div class="bx ct">${+(b.content[2] - b.content[0]).toFixed(2)} × ${+(b.content[5] - b.content[1]).toFixed(2)}</div>`)))}</div>`
      : '<div class="scan-note">This element is not rendered, so it has no box.</div>';
    return `${box}
<div class="el-sec"><h4>Box</h4>${kv([['display', disp], ['position', map.get('position')], ['box-sizing', map.get('box-sizing')], ['z-index', map.get('z-index')], ['overflow', map.get('overflow-x') === map.get('overflow-y') ? map.get('overflow-x') : `${map.get('overflow-x')} ${map.get('overflow-y')}`], ['top', map.get('position') !== 'static' ? map.get('top') : ''], ['left', map.get('position') !== 'static' ? map.get('left') : ''], ['float', map.get('float')]])}${b ? `<div class="cp"><span class="pn">on screen</span><span class="pv"><span class="nm">${Math.round(b.border[0])}</span>, <span class="nm">${Math.round(b.border[1])}</span></span></div>` : ''}</div>
${/flex/.test(disp) ? `<div class="el-sec"><h4>Flex container</h4>${kv([['flex-direction', map.get('flex-direction')], ['flex-wrap', map.get('flex-wrap')], ['justify-content', map.get('justify-content')], ['align-items', map.get('align-items')], ['gap', map.get('row-gap') === map.get('column-gap') ? map.get('row-gap') : `${map.get('row-gap')} ${map.get('column-gap')}`]])}<button type="button" class="dv-b el-grid${E.flex.has(n.nodeId) ? ' on' : ''}" data-dv="elflex">${lu('layout-grid')}Show flex overlay on the page</button></div>` : ''}
${/grid/.test(disp) ? `<div class="el-sec"><h4>Grid container</h4>${kv([['grid-template-columns', map.get('grid-template-columns')], ['grid-template-rows', map.get('grid-template-rows')], ['gap', map.get('row-gap')], ['align-items', map.get('align-items')]])}<button type="button" class="dv-b el-grid${E.grid.has(n.nodeId) ? ' on' : ''}" data-dv="elgrid">${lu('layout-grid')}Show grid overlay on the page</button></div>` : ''}
${parent && parent.nodeType === 1 && E.parentDisp && /flex|grid/.test(E.parentDisp) ? `<div class="el-sec"><h4>${/grid/.test(E.parentDisp) ? 'Grid' : 'Flex'} item</h4>${kv([['flex', map.get('flex-grow') + ' ' + map.get('flex-shrink') + ' ' + map.get('flex-basis')], ['align-self', map.get('align-self')], ['order', map.get('order') === '0' ? '' : map.get('order')]])}</div>` : ''}`;
  }
  async function listeners(id) {
    const s = E.side_;
    if (!s || s.id !== id) return;
    const out = [];
    const ids = [];
    for (let p = E.nodes.get(id); p; p = E.nodes.get(p.parentId)) ids.push(p.nodeId);
    for (const nid of ids) {
      const r = await CDP.try('DOM.resolveNode', { nodeId: nid, objectGroup: 'nisli-ev' });
      if (!r || !r.object || !r.object.objectId) continue;
      const l = await CDP.try('DOMDebugger.getEventListeners', { objectId: r.object.objectId });
      (l ? l.listeners : []).forEach(x => out.push({ ...x, on: nid }));
    }
    const w = await CDP.try('Runtime.evaluate', { expression: 'window', objectGroup: 'nisli-ev' });
    if (w && w.result && w.result.objectId) {
      const l = await CDP.try('DOMDebugger.getEventListeners', { objectId: w.result.objectId });
      (l ? l.listeners : []).forEach(x => out.push({ ...x, on: 'window' }));
    }
    CDP.try('Runtime.releaseObjectGroup', { objectGroup: 'nisli-ev' });
    if (E.side_ && E.side_.id === id) {
      E.side_.ev = out;
      D.soon('elements');
    }
  }
  function eventsPane(n) {
    const s = E.side_;
    if (!s || !s.ev) {
      if (s && !s.evAsked) {
        s.evAsked = true;
        listeners(n.nodeId);
      }
      return '<div class="scan-note">Collecting listeners…</div>';
    }
    if (!s.ev.length) return `<div class="empty">${lu('mouse-pointer-click')}<div>Nothing listens for events on this element or above it.</div></div>`;
    const by = {};
    s.ev.forEach(e => (by[e.type] = by[e.type] || []).push(e));
    return `<div class="el-evs">${Object.keys(by)
      .sort()
      .map(type =>
        by[type]
          .map(e => {
            const url = D.scriptUrl ? D.scriptUrl(e.scriptId) : '';
            const file = url ? (url.split('?')[0].split('/').pop() || url) + ':' + (e.lineNumber + 1) : '';
            const where = e.on === 'window' ? 'on window' : e.on === n.nodeId ? 'on this element' : `delegated from ${D.nodeLabel(e.on)}`;
            const fl = [e.useCapture ? 'capture' : '', e.passive ? 'passive' : '', e.once ? 'once' : ''].filter(Boolean).join(' · ');
            return `<div class="el-ev"><header><b>${h(type)}</b><span class="on">${where}${fl ? ` · ${fl}` : ''}</span>${file ? `<button type="button" class="src" data-elfile="${h(e.scriptId)}:${e.lineNumber}" title="${h(url)}">${h(file)}</button>` : ''}<button type="button" class="dv-b" data-elrmev="${h(type)}" data-on="${e.on}" data-sid="${h(e.scriptId)}" data-ln="${e.lineNumber}" data-col="${e.columnNumber}" data-cap="${e.useCapture ? 1 : 0}" title="Remove this listener">${lu('trash')}</button></header><code>${h((e.handler && e.handler.description) || 'function').slice(0, 160)}</code></div>`;
          })
          .join(''),
      )
      .join('')}</div>`;
  }
  const SIDES = [['styles', 'Styles'], ['computed', 'Computed'], ['layout', 'Layout'], ['events', 'Listeners']];
  function sidePanel(n) {
    CAS = null;
    const pane = E.side === 'computed' ? computedPane() : E.side === 'layout' ? layoutPane(n) : E.side === 'events' ? eventsPane(n) : stylesPane(n);
    return `<div class="el-side"><div class="dv-tabs">${SIDES.map(([k, l]) => `<button type="button" class="dv-tab${E.side === k ? ' on' : ''}" data-elside="${k}">${l}</button>`).join('')}</div><div class="dv-scroll el-pane">${pane}</div></div>`;
  }

  V.elements = box => {
    if (!E.doc) {
      box.innerHTML = `<div class="dv-off">${lu('code-xml')}<div>Reading the page…</div></div>`;
      return;
    }
    const out = [];
    rowsOf(E.doc, 0, out);
    flash.clear();
    const n = sel();
    const wide = D.dev.getBoundingClientRect().width >= 760;
    const count = E.find ? (E.hits.length ? `${E.hit + 1} of ${E.total || E.hits.length}` : E.searching ? '…' : 'no match') : '';
    box.innerHTML = `<div class="el${wide ? ' wide' : ''}"><div class="el-main"><div class="el-bar find"><span class="fi">${lu('search')}</span><input class="dv-in" data-keep="elfind" data-find placeholder="Find by text, selector or XPath" value="${h(E.find)}" spellcheck="false"><span class="cnt">${count}</span><button type="button" class="dv-b" data-dv="elprev" title="Previous match   Shift Enter"${E.hits.length ? '' : ' disabled'}>${lu('arrow-up')}</button><button type="button" class="dv-b" data-dv="elnext" title="Next match   Enter"${E.hits.length ? '' : ' disabled'}>${lu('arrow-down')}</button><span class="sep"></span><button type="button" class="dv-b" data-dv="elundo" title="Undo   Ctrl Z">${lu('undo-2')}</button></div><div class="dv-scroll el-scroll"><div class="el-tree" data-tree data-keep="eltree" tabindex="0">${out.join('')}</div></div>${n ? crumbs(n) : ''}</div>${n && n.nodeType === 1 ? sidePanel(n) : `<div class="el-side"><div class="empty">${lu('mouse-pointer-click')}<div>Select an element, or press <b>Ctrl Shift C</b> and click something on the page.</div></div></div>`}</div>`;
  };
  D.busy = () => !!$('.el-edit', D.dev);

  async function mark() {
    await CDP.try('DOM.markUndoableState');
  }
  async function objOf(id) {
    const r = await CDP.try('DOM.resolveNode', { nodeId: id, objectGroup: 'nisli-el' });
    return r && r.object && r.object.objectId;
  }
  async function callOn(id, fn, args = []) {
    const o = await objOf(id);
    if (!o) return null;
    const r = await CDP.try('Runtime.callFunctionOn', { objectId: o, functionDeclaration: fn, arguments: args.map(value => ({ value })), returnByValue: true });
    return r && r.result ? r.result.value : null;
  }
  const SELECTOR_FN = `function(kind){function esc(s){return CSS.escape(s)}function sel(el){var parts=[];for(var p=el;p&&p.nodeType===1;p=p.parentElement){if(p.id){parts.unshift('#'+esc(p.id));break}var s=p.localName;var cls=[].slice.call(p.classList).filter(function(c){return c!=='__nisli-hide'});if(cls.length)s+='.'+cls.slice(0,2).map(esc).join('.');var par=p.parentElement;if(par){var same=[].filter.call(par.children,function(x){return x.localName===p.localName});if(same.length>1){var uniq=cls.length&&[].filter.call(par.children,function(x){return cls.slice(0,2).every(function(c){return x.classList.contains(c)})}).length===1;if(!uniq)s+=':nth-of-type('+(same.indexOf(p)+1)+')'}}parts.unshift(s);try{if(document.querySelectorAll(parts.join(' > ')).length===1)break}catch(e){}}return parts.join(' > ')}function xp(el){var parts=[];for(var p=el;p&&p.nodeType===1;p=p.parentElement){if(p.id){parts.unshift('//*[@id="'+p.id+'"]');return parts.join('/')}var par=p.parentElement;var same=par?[].filter.call(par.children,function(x){return x.localName===p.localName}):[];parts.unshift(p.localName+(same.length>1?'['+(same.indexOf(p)+1)+']':''))}return '/'+parts.join('/')}if(kind==='xpath')return xp(this);if(kind==='js')return 'document.querySelector('+JSON.stringify(sel(this))+')';return sel(this)}`;

  async function hideSheet() {
    if (E.hideSheet) return;
    const tree = await CDP.try('Page.getFrameTree');
    const fid = tree && tree.frameTree.frame.id;
    if (!fid) return;
    const s = await CDP.try('CSS.createStyleSheet', { frameId: fid });
    if (!s) return;
    E.hideSheet = s.styleSheetId;
    await CDP.try('CSS.setStyleSheetText', { styleSheetId: s.styleSheetId, text: '.__nisli-hide { visibility: hidden !important; }' });
  }
  async function hideNode(id) {
    const n = E.nodes.get(id);
    if (!n || n.nodeType !== 1) return;
    await hideSheet();
    const c = (attr(n, 'class') || '').split(/\s+/).filter(Boolean);
    const on = c.includes('__nisli-hide');
    const next = on ? c.filter(x => x !== '__nisli-hide') : [...c, '__nisli-hide'];
    if (next.length) await CDP.try('DOM.setAttributeValue', { nodeId: id, name: 'class', value: next.join(' ') });
    else await CDP.try('DOM.removeAttribute', { nodeId: id, name: 'class' });
    await mark();
  }
  async function deleteNode(id) {
    const n = E.nodes.get(id);
    if (!n || n.nodeType === 9 || (n.localName === 'html' && !E.nodes.get(n.parentId).parentId)) return D.toast('The page root cannot be deleted');
    const rows = $$('.el-tree .el-row[data-id]', D.dev).map(x => Number(x.dataset.id));
    const prev = rows[rows.indexOf(id) - 1];
    await CDP.try('DOM.removeNode', { nodeId: id });
    await mark();
    select(E.nodes.has(prev) ? prev : n.parentId);
  }
  async function expandAll(id, on) {
    const n = E.nodes.get(id);
    if (!n) return;
    if (on) {
      await CDP.try('DOM.requestChildNodes', { nodeId: id, depth: -1 });
      const walk = x => {
        E.open.add(x.nodeId);
        kids(x).forEach(walk);
      };
      setTimeout(() => {
        walk(E.nodes.get(id));
        D.paint();
      }, 60);
    } else {
      const walk = x => {
        E.open.delete(x.nodeId);
        kids(x).forEach(walk);
      };
      walk(n);
      D.paint();
    }
  }
  async function toggleBp(id, type) {
    const set = E.bps.get(id) || new Set();
    const on = !set.has(type);
    await CDP.try(on ? 'DOMDebugger.setDOMBreakpoint' : 'DOMDebugger.removeDOMBreakpoint', { nodeId: id, type });
    if (on) set.add(type);
    else set.delete(type);
    if (set.size) E.bps.set(id, set);
    else E.bps.delete(id);
    D.toast(on ? `Will pause on ${type} of this element` : 'DOM breakpoint removed');
    D.paint();
  }
  function menuFor(id, x, y) {
    const n = E.nodes.get(id);
    if (!n) return;
    const row = () => $(`.el-tree .el-row[data-id="${id}"]`, D.dev);
    const el = n.nodeType === 1;
    const bp = E.bps.get(id) || new Set();
    D.menu(
      [
        el && ['Edit attributes', 'Enter', () => row() && editAttrs(row(), id)],
        el && ['Edit as HTML', 'F2', () => row() && editHTML(row(), id)],
        el && ['Add attribute', '', () => row() && editAttrs(row(), id, null, true)],
        '-',
        ['Copy element', 'Ctrl C', async () => D.copy((await CDP.try('DOM.getOuterHTML', { nodeId: id })).outerHTML, 'Element')],
        el && ['Copy selector', '', async () => D.copy(await callOn(id, SELECTOR_FN, ['css']), 'Selector')],
        el && ['Copy JS path', '', async () => D.copy(await callOn(id, SELECTOR_FN, ['js']), 'JS path')],
        el && ['Copy XPath', '', async () => D.copy(await callOn(id, SELECTOR_FN, ['xpath']), 'XPath')],
        el && ['Copy styles', '', () => copyStyles()],
        '-',
        el && [(attr(n, 'class') || '').includes('__nisli-hide') ? 'Show element' : 'Hide element', 'H', () => hideNode(id)],
        ['Delete element', 'Del', () => deleteNode(id)],
        el && ['Scroll into view', '', () => CDP.try('DOM.scrollIntoViewIfNeeded', { nodeId: id })],
        el && ['Focus', '', () => CDP.try('DOM.focus', { nodeId: id })],
        el && ['Store as global variable', '', () => storeGlobal(id)],
        '-',
        el && [`${bp.has('subtree-modified') ? '✓ ' : ''}Break on subtree changes`, '', () => toggleBp(id, 'subtree-modified')],
        el && [`${bp.has('attribute-modified') ? '✓ ' : ''}Break on attribute changes`, '', () => toggleBp(id, 'attribute-modified')],
        el && [`${bp.has('node-removed') ? '✓ ' : ''}Break on node removal`, '', () => toggleBp(id, 'node-removed')],
        '-',
        ['Expand everything inside', 'Alt →', () => expandAll(id, true)],
        ['Collapse everything inside', 'Alt ←', () => expandAll(id, false)],
        '-',
        ['Pin to Notes', '', async () => D.addNote({ sev: 'i', title: `<${n.localName || n.nodeName}> ${el ? await callOn(id, SELECTOR_FN, ['css']) : ''}`, detail: ((await CDP.try('DOM.getOuterHTML', { nodeId: id })) || { outerHTML: '' }).outerHTML.slice(0, 600) })],
      ],
      x,
      y,
    );
  }
  let temp = 0;
  async function storeGlobal(id) {
    const name = `temp${++temp}`;
    await callOn(id, `function(){ window.${name} = this; }`);
    if (D.conLine) D.conLine({ k: 'u', t: name });
    D.toast(`Stored as ${name}`);
  }
  function copyStyles() {
    const cas = cascade();
    if (!cas) return;
    D.copy(
      cas.blocks
        .filter(b => !b.ua)
        .flatMap(b => b.decls.filter(d => !d.dead && !d.off))
        .map(d => `${d.name}: ${d.value}${d.imp ? ' !important' : ''};`)
        .join('\n'),
      'Styles',
    );
  }

  function inlineEdit(host, value, opts) {
    const inp = document.createElement(opts.area ? 'textarea' : 'input');
    inp.className = 'el-edit' + (opts.cls ? ' ' + opts.cls : '');
    inp.spellcheck = false;
    inp.value = value;
    if (opts.placeholder) inp.placeholder = opts.placeholder;
    host(inp);
    const fit = () => !opts.area && (inp.style.width = Math.max(opts.min || 80, inp.value.length * 7 + 26) + 'px');
    if (opts.area) inp.style.height = Math.min(380, Math.max(90, inp.scrollHeight + 6)) + 'px';
    fit();
    inp.focus();
    if (opts.range) inp.setSelectionRange(...opts.range);
    else inp.select();
    const done = ok => {
      if (inp._done) return;
      inp._done = true;
      if (ok) Promise.resolve(opts.commit(inp.value)).finally(() => D.paint());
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
    inp.addEventListener('input', () => {
      fit();
      if (opts.live) opts.live(inp.value);
    });
    inp.addEventListener('blur', () => done(true));
    return inp;
  }
  function editAttrs(row, id, focusName, adding) {
    const n = E.nodes.get(id);
    const txt = $('.txt', row);
    const raw = attrs(n).map(([k, v]) => `${k}="${v.replace(/[&"\r\n]/g, c => ({ '&': '&amp;', '"': '&quot;', '\r': '&#13;', '\n': '&#10;' }[c]))}"`).join(' ');
    const value = adding ? raw + (raw ? ' ' : '') : raw;
    const at = focusName ? raw.indexOf(focusName + '="') : -1;
    const s = at + (focusName || '').length + 2;
    txt.innerHTML = `<span class="et">&lt;<span class="en">${h(n.localName)}</span></span> `;
    inlineEdit(inp => txt.append(inp), value, {
      min: 160,
      range: adding ? [value.length, value.length] : at >= 0 ? [s, Math.max(s, raw.indexOf('"', s))] : null,
      commit: async v => {
        if (v.trim() === raw.trim()) return;
        const tmp = document.createElement('template');
        tmp.innerHTML = `<x ${v}></x>`;
        const x = tmp.content.firstElementChild;
        if (!x) return;
        const keep = new Set([...x.attributes].map(a => a.name));
        const orig = new Map(attrs(n).map(([k]) => [k.toLowerCase(), k]));
        for (const [k] of attrs(n)) if (!keep.has(k.toLowerCase())) await CDP.try('DOM.removeAttribute', { nodeId: id, name: k });
        for (const a of x.attributes) {
          const name = orig.get(a.name) || a.name;
          if (attr(n, name) !== a.value) await CDP.try('DOM.setAttributeValue', { nodeId: id, name, value: a.value });
        }
        await mark();
      },
    });
  }
  function editText(row, id) {
    const n = E.nodes.get(id);
    const txt = $('.txt', row);
    const all = n.nodeValue;
    const t = all.trim();
    const at = all.indexOf(t);
    const shown = /\n/.test(t) ? t.replace(/\r\n?/g, '\n') : t.replace(/\r/g, '');
    txt.textContent = '';
    inlineEdit(inp => txt.append(inp), t, {
      area: /\n/.test(t),
      commit: async v => {
        if (v === shown) return;
        await CDP.try('DOM.setNodeValue', { nodeId: id, value: all.slice(0, at) + v + all.slice(at + t.length) });
        await mark();
      },
    });
  }
  async function editHTML(row, id) {
    const r = await CDP.try('DOM.getOuterHTML', { nodeId: id });
    if (!r) return;
    const hint = document.createElement('div');
    hint.className = 'el-hint';
    hint.innerHTML = '<kbd>Ctrl Enter</kbd> apply <kbd>Esc</kbd> cancel';
    inlineEdit(
      ta => {
        row.replaceWith(ta);
        ta.after(hint);
      },
      r.outerHTML,
      {
        area: true,
        cls: 'html',
        range: [0, 0],
        commit: async v => {
          if (v === r.outerHTML) return;
          const out = await CDP.try('DOM.setOuterHTML', { nodeId: id, outerHTML: v });
          if (out) await mark();
        },
      },
    );
  }

  function blockAt(key) {
    const [g, i] = key.split(':');
    if (!CAS) CAS = cascade();
    if (!CAS) return null;
    if (g === 'own') return CAS.blocks[Number(i)];
    const grp = CAS.inherited[Number(g.slice(3))];
    return grp ? grp.blocks[Number(i)] : null;
  }
  function offsetIn(style, line, col) {
    const r = style.range;
    const lines = style.cssText.split('\n');
    if (line === r.startLine) return col - r.startColumn;
    let o = lines[0].length + 1;
    for (let l = r.startLine + 1; l < line; l++) o += (lines[l - r.startLine] || '').length + 1;
    return o + col;
  }
  async function writeStyle(style, text) {
    if (style.range && style.styleSheetId) {
      const r = await CDP.try('CSS.setStyleTexts', { edits: [{ styleSheetId: style.styleSheetId, range: style.range, text }] });
      if (r && r.styles && r.styles[0]) Object.assign(style, r.styles[0]);
      return !!r;
    }
    if (E.sel != null) return !!(await CDP.try('DOM.setAttributeValue', { nodeId: E.sel, name: 'style', value: text.trim() }));
    return false;
  }
  function withDecl(style, prop, replacement) {
    const t = style.cssText || '';
    if (!prop.range || !style.range) return null;
    const a = offsetIn(style, prop.range.startLine, prop.range.startColumn);
    const b = offsetIn(style, prop.range.endLine, prop.range.endColumn);
    return t.slice(0, a) + replacement + t.slice(b);
  }
  async function setDecl(key, idx, value) {
    const b = blockAt(key);
    if (!b) return;
    const d = b.decls[idx];
    const repl = value === '' ? '' : `${d.name}: ${value}${d.imp && !/!important/.test(value) ? ' !important' : ''};`;
    const text = withDecl(b.style, d.p, repl);
    if (text == null) return;
    await writeStyle(b.style, text);
  }
  async function toggleDecl(key, idx) {
    const b = blockAt(key);
    if (!b) return;
    const d = b.decls[idx];
    const raw = d.p.text || `${d.name}: ${d.value};`;
    const repl = d.off ? raw.replace(/^\/\*\s*/, '').replace(/\s*\*\/$/, '') : `/* ${raw} */`;
    const text = withDecl(b.style, d.p, repl);
    if (text == null) return;
    await writeStyle(b.style, text);
    await side(E.sel, true);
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
    const [key, i] = span.dataset.elval.split('|');
    const b = blockAt(key);
    if (!b) return;
    const idx = Number(i);
    const d = b.decls[idx];
    const cur = d.value + (d.imp ? ' !important' : '');
    const orig = b.style.cssText;
    let previewing = false;
    let liveT = 0;
    const preview = v => {
      clearTimeout(liveT);
      liveT = setTimeout(async () => {
        const text = withDecl({ ...b.style, cssText: orig }, d.p, `${d.name}: ${v};`);
        if (text != null) {
          previewing = true;
          await CDP.try('CSS.setStyleTexts', { edits: [{ styleSheetId: b.style.styleSheetId, range: b.style.range, text }] }).then(r => r && r.styles && Object.assign(b.style, r.styles[0]));
        }
      }, 60);
    };
    inlineEdit(inp => span.replaceWith(inp), cur, {
      cls: 'v',
      min: 50,
      live: preview,
      key: (e, inp) => nudge(e, inp, preview),
      commit: async v => {
        clearTimeout(liveT);
        v = v.trim().replace(/;$/, '');
        if (previewing) b.style.cssText = orig;
        if (v === cur && !previewing) return;
        const text = withDecl({ ...b.style, cssText: orig, range: b.style.range }, d.p, v === '' ? '' : `${d.name}: ${v};`);
        if (text != null) await writeStyle(b.style, text);
        await side(E.sel, true);
      },
    });
  }
  function addDecl() {
    const n = sel();
    const sec = $('.el-rule[data-block="own:0"]', D.dev);
    if (!n || !sec) return;
    const b = blockAt('own:0');
    const row = document.createElement('div');
    row.className = 'dc adding';
    $('footer', sec).before(row);
    inlineEdit(inp => row.append(inp), '', {
      placeholder: 'property: value',
      min: 160,
      commit: async v => {
        const m = v.match(/^\s*([\w-]+)\s*:\s*(.+?)\s*;?\s*$/);
        if (!m) return;
        const t = (b && b.style.cssText) || '';
        const next = (t.trim() ? t.replace(/;?\s*$/, '; ') : '') + `${m[1]}: ${m[2]};`;
        await writeStyle(b ? b.style : {}, b && b.style.range ? (t.trim() ? t.replace(/\s*$/, '') + (t.trim().endsWith(';') ? ' ' : '; ') : '') + `${m[1]}: ${m[2]};` : next);
        await side(E.sel, true);
      },
    });
  }

  async function runFind() {
    const q = E.find.trim();
    if (E.searchId) CDP.try('DOM.discardSearchResults', { searchId: E.searchId });
    E.searchId = null;
    E.hits = [];
    E.total = 0;
    if (!q) return D.paint();
    E.searching = true;
    const r = await CDP.try('DOM.performSearch', { query: q, includeUserAgentShadowDOM: false });
    E.searching = false;
    if (!r || q !== E.find.trim()) return D.paint();
    E.searchId = r.searchId;
    E.total = r.resultCount;
    if (r.resultCount) {
      const res = await CDP.try('DOM.getSearchResults', { searchId: r.searchId, fromIndex: 0, toIndex: Math.min(r.resultCount, 500) });
      E.hits = res ? res.nodeIds.filter(id => id) : [];
    }
    E.hit = 0;
    if (E.hits.length) {
      reveal(E.hits[0]);
      select(E.hits[0], true);
    }
    D.paint();
  }
  function goHit(step) {
    if (!E.hits.length) return;
    E.hit = (E.hit + step + E.hits.length) % E.hits.length;
    reveal(E.hits[E.hit]);
    select(E.hits[E.hit], true);
    D.paint();
  }

  let hovT = 0;
  let hovId = null;
  function hover(id) {
    if (hovId === id) return;
    hovId = id;
    clearTimeout(hovT);
    hovT = setTimeout(() => {
      if (id == null) CDP.try('Overlay.hideHighlight');
      else CDP.try('Overlay.highlightNode', { highlightConfig: HL, nodeId: id });
    }, 30);
  }
  D.hoverNode = hover;

  A.pick = async () => {
    if (D.picking) return D.unpick();
    D.picking = true;
    D.chrome();
    await CDP.try('Overlay.setInspectMode', { mode: 'searchForNode', highlightConfig: HL });
    CDP.shell('picking', { on: true });
  };
  D.unpick = async () => {
    D.picking = false;
    D.chrome();
    await CDP.try('Overlay.setInspectMode', { mode: 'none', highlightConfig: HL });
    CDP.shell('picking', { on: false });
  };
  CDP.on('Overlay.inspectNodeRequested', async p => {
    const r = await CDP.try('DOM.pushNodesByBackendIdsToFrontend', { backendNodeIds: [p.backendNodeId] });
    await D.unpick();
    const id = r && r.nodeIds[0];
    if (id) {
      D.selectNode(id);
      CDP.shell('focus');
    }
  });
  CDP.on('Overlay.inspectModeCanceled', () => {
    D.picking = false;
    D.chrome();
    CDP.shell('picking', { on: false });
  });
  D.inspectAt = async (x, y) => {
    const r = await CDP.try('DOM.getNodeForLocation', { x: Math.round(x), y: Math.round(y), includeUserAgentShadowDOM: false, ignorePointerEventsNone: true });
    if (!r) return;
    const p = await CDP.try('DOM.pushNodesByBackendIdsToFrontend', { backendNodeIds: [r.backendNodeId] });
    const id = p && p.nodeIds[0];
    if (id) D.selectNode(id);
  };

  A.elprev = () => goHit(-1);
  A.elnext = () => goHit(1);
  A.elundo = async () => {
    await CDP.try('DOM.undo');
    stale();
  };
  A.elcls = () => {
    E.cls = !E.cls;
    D.paint();
  };
  A.elhov = () => {
    E.hov = !E.hov;
    D.paint();
  };
  A.eladd = () => addDecl();
  A.elall = () => {
    E.all = !E.all;
    D.paint();
  };
  A.elgrid = async () => {
    const id = E.sel;
    if (E.grid.has(id)) E.grid.delete(id);
    else E.grid.add(id);
    await CDP.try('Overlay.setShowGridOverlays', { gridNodeHighlightConfigs: [...E.grid].map(nodeId => ({ nodeId, gridHighlightConfig: { showGridExtensionLines: true, showPositiveLineNumbers: true, showLineNames: true, gridBorderColor: { r: 244, g: 201, b: 142, a: 0.9 }, cellBorderColor: { r: 244, g: 201, b: 142, a: 0.5 }, cellBorderDash: true, rowGapColor: { r: 244, g: 201, b: 142, a: 0.12 }, columnGapColor: { r: 244, g: 201, b: 142, a: 0.12 } } })) });
    D.paint();
  };
  A.elflex = async () => {
    const id = E.sel;
    if (E.flex.has(id)) E.flex.delete(id);
    else E.flex.add(id);
    await CDP.try('Overlay.setShowFlexOverlays', { flexNodeHighlightConfigs: [...E.flex].map(nodeId => ({ nodeId, flexContainerHighlightConfig: { containerBorder: { color: { r: 244, g: 201, b: 142, a: 0.9 }, pattern: 'dashed' }, itemSeparator: { color: { r: 244, g: 201, b: 142, a: 0.5 }, pattern: 'dotted' }, mainDistributedSpace: { hatchColor: { r: 244, g: 201, b: 142, a: 0.5 } } } })) });
    D.paint();
  };

  D.after.elements = box => {
    const tree = $('[data-tree]', box);
    if (!tree) return;
    const rowOf = e => e.target.closest('.el-row[data-id]');
    const toggle = id => {
      if (E.open.has(id)) E.open.delete(id);
      else {
        E.open.add(id);
        want(id);
      }
    };
    tree.addEventListener('click', e => {
      const end = e.target.closest('.el-row[data-close]');
      const row = rowOf(e);
      const id = end ? Number(end.dataset.close) : row ? Number(row.dataset.id) : null;
      if (id == null) return;
      if (e.target.closest('.tw') && !end) {
        if (e.altKey) return expandAll(id, !E.open.has(id));
        toggle(id);
      }
      if (e.target.closest('.ell')) toggle(id);
      const n = E.nodes.get(id);
      if (n && (n.nodeType === 1 || n.nodeType === 9 || n.nodeType === 11) && E.sel !== id) select(id, true);
      D.paint();
    });
    tree.addEventListener('dblclick', e => {
      const row = rowOf(e);
      if (!row) return;
      const id = Number(row.dataset.id);
      const n = E.nodes.get(id);
      if (!n) return;
      if (n.nodeType === 3) return editText(row, id);
      if (n.nodeType !== 1) return;
      const only = (n.children || []).filter(visible);
      if (e.target.closest('.ex') && only.length === 1 && isText(only[0])) return editText(row, only[0].nodeId);
      const at = e.target.closest('[data-ea]');
      if (at || e.target.closest('.en')) return editAttrs(row, id, at && at.dataset.ea);
      if (kids(n).length || n.childNodeCount) {
        toggle(id);
        D.paint();
      }
    });
    tree.addEventListener('contextmenu', e => {
      const row = rowOf(e);
      if (!row) return;
      e.preventDefault();
      const id = Number(row.dataset.id);
      if (E.sel !== id) select(id, true);
      D.paint();
      menuFor(id, e.clientX, e.clientY);
    });
    tree.addEventListener('pointerover', e => {
      const row = rowOf(e) || e.target.closest('.el-row[data-close]');
      hover(row ? Number(row.dataset.id || row.dataset.close) : null);
    });
    tree.addEventListener('pointerleave', () => hover(null));
    tree.addEventListener('keydown', e => {
      const stop = () => {
        e.preventDefault();
        e.stopPropagation();
      };
      const rows = $$('.el-row[data-id]:not(.tx)', tree).map(x => Number(x.dataset.id));
      const i = rows.indexOf(E.sel);
      const go = id => {
        stop();
        if (id == null || id === E.sel) return;
        select(id, true);
        D.paint();
      };
      const k = e.key.toLowerCase();
      if (e.key === 'ArrowDown') return go(i < 0 ? rows[0] : rows[Math.min(rows.length - 1, i + 1)]);
      if (e.key === 'ArrowUp') return go(i < 0 ? rows[0] : rows[Math.max(0, i - 1)]);
      if (e.key === 'Home') return go(rows[0]);
      if (e.key === 'End') return go(rows[rows.length - 1]);
      if (k === 'z' && (e.ctrlKey || e.metaKey) && !e.shiftKey) return stop(), A.elundo();
      if ((k === 'z' && (e.ctrlKey || e.metaKey) && e.shiftKey) || (k === 'y' && e.ctrlKey)) return stop(), CDP.try('DOM.redo');
      const n = sel();
      if (!n) return;
      const id = E.sel;
      const row = $(`.el-row[data-id="${id}"]`, tree);
      const expandable = row && !$('.tw.leaf', row);
      if (e.key === 'ArrowRight') {
        stop();
        if (e.altKey) return expandAll(id, true);
        if (expandable && !E.open.has(id)) return toggle(id), D.paint();
        const first = kids(n).filter(visible).find(c => c.nodeType !== 3);
        if (E.open.has(id) && first) return go(first.nodeId);
        return;
      }
      if (e.key === 'ArrowLeft') {
        stop();
        if (e.altKey) return expandAll(id, false);
        if (E.open.has(id) && expandable) return toggle(id), D.paint();
        const up = E.nodes.get(n.parentId);
        if (up && up.nodeType !== 9) return go(up.nodeId);
        return;
      }
      if (n.nodeType !== 1) return;
      if (e.key === 'Enter' && row) return stop(), editAttrs(row, id);
      if (e.key === 'F2' && row) return stop(), editHTML(row, id);
      if (e.key === 'Delete' || e.key === 'Backspace') return stop(), deleteNode(id);
      if (k === 'h' && !e.ctrlKey && !e.altKey && !e.metaKey) return stop(), hideNode(id);
      if (k === 'c' && (e.ctrlKey || e.metaKey) && !e.shiftKey && !String(getSelection())) {
        stop();
        return CDP.try('DOM.getOuterHTML', { nodeId: id }).then(r => r && D.copy(r.outerHTML, 'Element'));
      }
      if (e.key === 'ContextMenu' && row) {
        stop();
        const rr = row.getBoundingClientRect();
        return menuFor(id, rr.left + 40, rr.bottom);
      }
    });
    const find = $('[data-keep="elfind"]', box);
    let findT = 0;
    find.addEventListener('input', () => {
      E.find = find.value;
      clearTimeout(findT);
      findT = setTimeout(runFind, 220);
    });
    find.addEventListener('keydown', e => {
      e.stopPropagation();
      if (e.key === 'Enter') {
        e.preventDefault();
        clearTimeout(findT);
        if (E.find !== find.value || !E.searchId) {
          E.find = find.value;
          return runFind();
        }
        goHit(e.shiftKey ? -1 : 1);
      }
      if (e.key === 'Escape') {
        E.find = '';
        E.hits = [];
        D.paint();
        const t = $('[data-tree]', D.dev);
        if (t) t.focus({ preventScroll: true });
      }
    });
    const side_ = $('.el-side', box);
    side_.addEventListener('click', async e => {
      const tab = e.target.closest('[data-elside]');
      if (tab) {
        E.side = tab.dataset.elside;
        if (E.side === 'events' && E.side_) E.side_.evAsked = false;
        return D.paint();
      }
      const cr = e.target.closest('[data-crumb]');
      if (cr) return select(Number(cr.dataset.crumb));
      const ck = e.target.closest('[data-elck]');
      if (ck) {
        const [key, i] = ck.dataset.elck.split('|');
        return toggleDecl(key, Number(i));
      }
      const pv = e.target.closest('[data-elval]');
      if (pv) return editValue(pv);
      const src = e.target.closest('[data-elsrc]');
      if (src) {
        const b = blockAt(src.dataset.elsrc);
        if (b && b.rule && D.openSheet) return D.openSheet(b.rule.styleSheetId, b.rule.style.range ? b.rule.style.range.startLine : 0);
        return;
      }
      const fl = e.target.closest('[data-elfile]');
      if (fl) {
        const [sid, line] = fl.dataset.elfile.split(':');
        if (D.openScript) D.openScript(sid, Number(line));
        return;
      }
      const rm = e.target.closest('[data-elrmev]');
      if (rm) {
        const on = rm.dataset.on;
        const type = rm.dataset.elrmev;
        const r = on === 'window' ? await CDP.try('Runtime.evaluate', { expression: 'window', objectGroup: 'nisli-ev' }) : await CDP.try('DOM.resolveNode', { nodeId: Number(on), objectGroup: 'nisli-ev' });
        const oid = r && (r.result || r.object) && (r.result || r.object).objectId;
        if (oid) {
          const l = await CDP.try('DOMDebugger.getEventListeners', { objectId: oid });
          const x = l && l.listeners.find(y => y.type === type && y.scriptId === rm.dataset.sid && y.lineNumber === Number(rm.dataset.ln) && y.columnNumber === Number(rm.dataset.col) && y.useCapture === (rm.dataset.cap === '1'));
          if (x && x.handler && x.handler.objectId) await CDP.try('Runtime.callFunctionOn', { objectId: oid, functionDeclaration: 'function(t,f,c){this.removeEventListener(t,f,c)}', arguments: [{ value: type }, { objectId: x.handler.objectId }, { value: x.useCapture }] });
        }
        E.side_.ev = null;
        E.side_.evAsked = false;
        return D.paint();
      }
      const cl = e.target.closest('input[data-elcls]');
      if (cl) {
        const n = sel();
        const c = cl.dataset.elcls;
        const list = (attr(n, 'class') || '').split(/\s+/).filter(Boolean);
        if (!E.offCls || E.offCls.id !== n.nodeId) E.offCls = { id: n.nodeId, list: [] };
        if (cl.checked) {
          E.offCls.list = E.offCls.list.filter(x => x !== c);
          list.push(c);
        } else {
          E.offCls.list.push(c);
          list.splice(list.indexOf(c), 1);
        }
        await CDP.try('DOM.setAttributeValue', { nodeId: n.nodeId, name: 'class', value: list.join(' ') });
        return;
      }
      const hv = e.target.closest('input[data-elhov]');
      if (hv) {
        const id = E.sel;
        const cur = new Set(E.forced.get(id) || []);
        if (hv.checked) cur.add(hv.dataset.elhov);
        else cur.delete(hv.dataset.elhov);
        E.forced.set(id, [...cur]);
        await CDP.try('CSS.forcePseudoState', { nodeId: id, forcedPseudoClasses: [...cur] });
        D.testing(':hov', [...E.forced.values()].some(x => x.length));
        return side(id, true);
      }
    });
    side_.addEventListener('input', e => {
      const t = e.target;
      if (t.dataset.keep === 'elsf') {
        E.sf = t.value;
        clearTimeout(E._st);
        E._st = setTimeout(() => D.paint(), 120);
      } else if (t.dataset.keep === 'elcf') {
        E.cf = t.value;
        clearTimeout(E._ct);
        E._ct = setTimeout(() => D.paint(), 120);
      }
    });
    side_.addEventListener('keydown', async e => {
      e.stopPropagation();
      if (e.target.dataset.keep !== 'elnewcls' || e.key !== 'Enter') return;
      const n = sel();
      const v = e.target.value.trim().replace(/^\./, '');
      if (!n || !v) return;
      const list = (attr(n, 'class') || '').split(/\s+/).filter(Boolean);
      v.split(/[\s.]+/).filter(Boolean).forEach(c => !list.includes(c) && list.push(c));
      e.target.value = '';
      await CDP.try('DOM.setAttributeValue', { nodeId: n.nodeId, name: 'class', value: list.join(' ') });
    });
    side_.addEventListener('pointerover', e => {
      const cr = e.target.closest('[data-crumb]');
      if (cr) return hover(Number(cr.dataset.crumb));
      if (e.target.closest('.el-box')) return hover(E.sel);
    });
    side_.addEventListener('pointerleave', () => hover(null));
    const cb = $('.el-crumbs', box);
    if (cb) {
      cb.addEventListener('click', e => {
        const b = e.target.closest('[data-crumb]');
        if (b) select(Number(b.dataset.crumb));
      });
      cb.addEventListener('pointerover', e => {
        const b = e.target.closest('[data-crumb]');
        hover(b ? Number(b.dataset.crumb) : null);
      });
      cb.addEventListener('pointerleave', () => hover(null));
      cb.scrollLeft = cb.scrollWidth;
    }
    const s = $('.el-row.sel', tree);
    if (s && E.shown !== E.sel) {
      E.shown = E.sel;
      const sc = s.closest('.dv-scroll');
      const r = s.getBoundingClientRect();
      const b = sc.getBoundingClientRect();
      if (r.top < b.top + 4 || r.bottom > b.bottom - 4) sc.scrollTop += r.top - b.top - b.height / 2 + r.height / 2;
    }
    if (E.side === 'layout' && E.sel != null) {
      const n = sel();
      const p = n && E.nodes.get(n.parentId);
      if (p && p.nodeType === 1 && E.parentFor !== n.nodeId) {
        E.parentFor = n.nodeId;
        CDP.try('CSS.getComputedStyleForNode', { nodeId: p.nodeId }).then(r => {
          const d = r && r.computedStyle.find(x => x.name === 'display');
          E.parentDisp = d ? d.value : '';
          D.soon('elements');
        });
      }
    }
  };
  D.selectedId = () => E.sel;
})();
