window.NISLI_LOGOS = (() => {
  const names = {
    wisp: 'Wisp',
    line: 'Line wisp',
    mono: 'One-piece wisp',
  };
  const order = Object.keys(names);
  const warm = 'style="stop-color:var(--accent,#f4c98e)"';
  const pale = 'style="stop-color:var(--vapor,#e9eef6)"';

  function curl(o) {
    const n = 64;
    const left = [];
    const right = [];
    for (let i = 0; i <= n; i++) {
      const t = i / n;
      const a = ((o.a0 + o.sweep * t) * Math.PI) / 180;
      const r = o.r0 + (o.r1 - o.r0) * Math.pow(t, o.curve || 0.9);
      const w = o.w * Math.pow(t, o.taper || 0.8);
      const x = o.cx + r * Math.cos(a);
      const y = o.cy + r * Math.sin(a);
      left.push([x + (Math.cos(a) * w) / 2, y + (Math.sin(a) * w) / 2]);
      right.push([x - (Math.cos(a) * w) / 2, y - (Math.sin(a) * w) / 2]);
    }
    const f = p => `${p[0].toFixed(2)} ${p[1].toFixed(2)}`;
    const half = (o.w / 2).toFixed(2);
    return `M${left.map(f).join('L')}A${half} ${half} 0 0 1 ${f(right[n])}L${right.slice(0, n).reverse().map(f).join('L')}Z`;
  }

  function spine(o) {
    const pts = [];
    for (let i = 0; i <= 64; i++) {
      const t = i / 64;
      const a = ((o.a0 + o.sweep * t) * Math.PI) / 180;
      const r = o.r0 + (o.r1 - o.r0) * t;
      pts.push(`${(o.cx + r * Math.cos(a)).toFixed(2)} ${(o.cy + r * Math.sin(a)).toFixed(2)}`);
    }
    return 'M' + pts.join('L');
  }

  function draw(id, uid) {
    const m = `nl-${id}-${uid}`;
    const shape = { cx: 12.4, cy: 12.6, a0: 140, sweep: 335, r0: 10.2, r1: 5.2, w: 3.7, taper: 0.8, curve: 1 };
    const fade = `<linearGradient id="${m}-l" gradientUnits="userSpaceOnUse" x1="4" y1="21" x2="15" y2="7"><stop offset="0" ${pale} stop-opacity="0"/><stop offset=".42" ${pale}/><stop offset="1" ${pale}/></linearGradient>`;
    if (id === 'line') {
      return `<defs>${fade}</defs><path d="${spine(shape)}" fill="none" stroke="url(#${m}-l)" stroke-width="3" stroke-linecap="round" stroke-linejoin="round"/><circle cx="12.4" cy="12.6" r="2.35" style="fill:var(--accent,#f4c98e)"/>`;
    }
    if (id === 'mono') {
      return `<defs><radialGradient id="${m}-r" gradientUnits="userSpaceOnUse" cx="12.4" cy="12.6" r="11"><stop offset="0" ${warm}/><stop offset=".46" ${warm}/><stop offset=".64" ${pale}/><stop offset=".8" ${pale}/><stop offset="1" ${pale} stop-opacity="0"/></radialGradient></defs><path d="${curl({ ...shape, sweep: 380, r1: 3.4, w: 3.9 })}" fill="url(#${m}-r)"/>`;
    }
    return `<defs>${fade}</defs><path d="${curl(shape)}" fill="url(#${m}-l)"/><circle cx="12.4" cy="12.6" r="2.4" style="fill:var(--accent,#f4c98e)"/>`;
  }

  function svg(id, opts = {}) {
    const pick = order.includes(id) ? id : order[0];
    const inner = draw(pick, opts.uid || 'a');
    if (!opts.tile) return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" aria-hidden="true">${inner}</svg>`;
    return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" aria-hidden="true"><rect width="24" height="24" rx="5.6" fill="#131a23"/><g transform="translate(3 3) scale(.75)">${inner}</g></svg>`;
  }

  function current() {
    try {
      const id = localStorage.getItem('nisli-logo');
      return order.includes(id) ? id : order[0];
    } catch (e) {
      return order[0];
    }
  }

  return { names, order, svg, current };
})();
