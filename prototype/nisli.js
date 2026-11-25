(() => {
  'use strict';

  const $ = (s, r = document) => r.querySelector(s);
  const el = (tag, cls, text) => {
    const n = document.createElement(tag);
    if (cls) n.className = cls;
    if (text != null) n.textContent = text;
    return n;
  };
  const esc = s => String(s).replace(/[&<>"]/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[c]));
  const hash = s => {
    let h = 2166136261;
    for (let i = 0; i < s.length; i++) {
      h ^= s.charCodeAt(i);
      h = Math.imul(h, 16777619);
    }
    return h >>> 0;
  };
  const rng = seed => () => {
    seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
    return seed / 4294967296;
  };
  const now = () => Date.now();
  const clamp = (v, lo, hi) => Math.min(hi, Math.max(lo, v));
  const cap = s => s.charAt(0).toUpperCase() + s.slice(1);
  const hsl = (h, s, l) => {
    h = (((h % 360) + 360) % 360) / 30;
    const a = s * Math.min(l, 1 - l);
    const f = n => {
      const k = (n + h) % 12;
      return l - a * Math.max(-1, Math.min(k - 3, 9 - k, 1));
    };
    return [f(0), f(8), f(4)];
  };
  const hex = c => [1, 3, 5].map(i => parseInt(c.slice(i, i + 2), 16) / 255);

  const OUT = 'cubic-bezier(.16,1,.3,1)';
  const shot = new URLSearchParams(location.search).get('shot');
  const FOLDS = { a: 'Small icons', b: 'Seam', c: 'Handle' };
  const urlFold = new URLSearchParams(location.search).get('fold');
  let fold = FOLDS[urlFold] ? urlFold : localStorage.getItem('nisli-fold');
  if (!FOLDS[fold]) fold = 'a';
  if (FOLDS[urlFold] && !shot) localStorage.setItem('nisli-fold', fold);
  const MODES = { a: 'Row under the tabs', b: 'Shelf button', c: 'Dock', d: 'Command bar only' };
  const urlMarks = new URLSearchParams(location.search).get('marks');
  let marksMode = MODES[urlMarks] ? urlMarks : localStorage.getItem('nisli-marks');
  if (!MODES[marksMode]) marksMode = 'a';
  if (MODES[urlMarks] && !shot) localStorage.setItem('nisli-marks', marksMode);
  const LAYS = ['Old strip', 'Two rows', 'Side rail', 'Side panel', 'Rows and rail'];
  const urlLay = new URLSearchParams(location.search).get('lay');
  const lay = Number(LAYS[urlLay] ? urlLay : MODES[urlMarks] ? 0 : 4);
  if (lay) marksMode = 'd';
  const SCALE = shot ? 0.12 : 0.5;
  const reduce = matchMedia('(prefers-reduced-motion: reduce)').matches;
  const PIN = '1234';

  const lu = n => `<svg class="ico" viewBox="0 0 24 24" aria-hidden="true">${window.NISLI_ICONS[n] || ''}</svg>`;
  const ICON = Object.fromEntries(
    Object.entries({ x: 'x', plus: 'plus', go: 'arrow-right', search: 'search', cmd: 'terminal', clock: 'history', space: 'layers', moon: 'moon', back: 'arrow-left', fwd: 'arrow-right', reload: 'rotate-cw', sound: 'volume-2', mute: 'volume-x', folder: 'folder', lock: 'lock', ext: 'puzzle', gear: 'settings', dock: 'panel-right' }).map(([k, n]) => [k, lu(n)]),
  );
  document.querySelectorAll('svg[data-ico]').forEach(n => (n.outerHTML = lu(n.dataset.ico)));

  const REAL = new Set(["bing.com", "buff.163.com", "crates.io", "create.roblox.com", "csfloat.com", "developer.mozilla.org", "discord.com", "docs.rs", "duckduckgo.com", "github.com", "google.com", "reddit.com", "roblox.com", "steamcommunity.com", "twitch.tv", "x.com", "youtube.com"]);
  const ownIcon = (uid = 'fav') => window.NISLI_LOGOS.svg(window.NISLI_LOGOS.current(), { uid });
  const favInner = (host, letter) => (host === 'nisli' ? ownIcon() : REAL.has(host) ? `<img src="icons/${host}.ico" alt="" draggable="false">` : esc(letter));
  const favHTML = d => `<span class="fav${REAL.has(d.host) || d.host === 'nisli' ? ' real' : ''}" style="--fh:${d.hue}">${favInner(d.host, d.letter)}</span>`;

  const MARKS = [
    'youtube.com',
    'twitch.tv/directory',
    'roblox.com',
    'github.com/nisli/nisli',
    'steamcommunity.com/market',
    'reddit.com/r/rust',
    'x.com',
    'discord.com/channels',
    ['Dev', ['create.roblox.com/docs', 'developer.mozilla.org', 'crates.io', 'docs.rs']],
    ['Trade', ['csfloat.com/search', 'buff.163.com/market']],
  ];

  const SITES = {
    'github.com': ['GitHub', 'repo', 'dark'],
    'docs.rs': ['Docs.rs', 'docs', 'light'],
    'developer.mozilla.org': ['MDN', 'docs', 'light'],
    'crates.io': ['crates.io', 'table', 'light'],
    'youtube.com': ['YouTube', 'video', 'dark'],
    'twitch.tv': ['Twitch', 'video', 'dark'],
    'discord.com': ['Discord', 'feed', 'dark'],
    'create.roblox.com': ['Creator Hub', 'table', 'dark'],
    'devforum.roblox.com': ['Developer Forum', 'feed', 'light'],
    'csfloat.com': ['CSFloat', 'video', 'dark'],
    'reddit.com': ['Reddit', 'feed', 'dark'],
    'x.com': ['X', 'feed', 'dark'],
    'steamcommunity.com': ['Steam Community', 'table', 'dark'],
    'roblox.com': ['Roblox', 'video', 'dark'],
    'buff.163.com': ['BUFF', 'table', 'light'],
    'localhost:5173': ['localhost:5173', 'table', 'light'],
    'accounts.example.com': ['Example', 'login', 'light'],
    'google.com': ['Google', 'search', 'light'],
    'chromewebstore.google.com': ['Chrome Web Store', 'video', 'light'],
    'duckduckgo.com': ['DuckDuckGo', 'search', 'light'],
    'bing.com': ['Bing', 'search', 'light'],
    'search.brave.com': ['Brave Search', 'search', 'light'],
    'acme-shop.test': ['Acme Shop', 'shop', 'light'],
  };

  const KIND_MB = { video: 310, feed: 240, table: 180, repo: 150, docs: 110, search: 90, login: 60, blank: 24, settings: 20, keys: 20 };

  const THEMES = [
    { id: 'dusk', name: 'Dusk', hue: 212, sat: 1, spread: 1, fog: [0.28, 0.69], deep: [0.36, 0.1], accent: '#f4c98e' },
    { id: 'ember', name: 'Ember', hue: 18, sat: 1.1, spread: 0.45, fog: [0.36, 0.6], deep: [0.44, 0.085], accent: '#ffb070' },
    { id: 'moss', name: 'Moss', hue: 150, sat: 0.9, spread: 0.6, fog: [0.22, 0.62], deep: [0.36, 0.085], accent: '#d9f28a' },
    { id: 'orchid', name: 'Orchid', hue: 285, sat: 1, spread: 0.7, fog: [0.3, 0.68], deep: [0.4, 0.1], accent: '#ffb3d9' },
    { id: 'crimson', name: 'Crimson', hue: 350, sat: 1.2, spread: 0.3, fog: [0.46, 0.5], deep: [0.55, 0.07], accent: '#ff5d73' },
    { id: 'abyss', name: 'Abyss', hue: 200, sat: 1.1, spread: 0.8, fog: [0.52, 0.36], deep: [0.6, 0.045], accent: '#6fe3ff' },
    { id: 'ash', name: 'Ash', hue: 220, sat: 0.1, spread: 0, fog: [0.03, 0.66], deep: [0.05, 0.085], accent: '#ffffff' },
  ];

  const ACCENTS = ['#f4c98e', '#ffb070', '#ff5d73', '#ffb3d9', '#b9a4ff', '#6fe3ff', '#d9f28a', '#ffffff'];

  const CHOICES = {
    motion: [['Calm', 1.5], ['Normal', 1], ['Quick', 0.6]],
    ws_switch: [['Slide', 'slide'], ['Drift', 'drift'], ['Fog', 'fog']],
    sleep_after_minutes: [['1 minute', 1], ['5 minutes', 5], ['15 minutes', 15], ['30 minutes', 30], ['1 hour', 60]],
    sleep_workspace_minutes: [['1 minute', 1], ['5 minutes', 5], ['10 minutes', 10], ['30 minutes', 30]],
    net_speed: [['64 KB/s', 0.064], ['256 KB/s', 0.256], ['1 MB/s', 1], ['4 MB/s', 4], ['16 MB/s', 16]],
    rail_side: [['Right', 'right'], ['Left', 'left'], ['Third row', 'row']],
    search: [['Google', 'google.com'], ['DuckDuckGo', 'duckduckgo.com'], ['Bing', 'bing.com'], ['Brave', 'search.brave.com']],
    home_count: [['4', 4], ['8', 8], ['12', 12], ['16', 16]],
  };

  const DEFAULTS = {
    theme: 'dusk',
    accent: '#f4c98e',
    mist: 1,
    motion: 1,
    ws_switch: 'slide',
    tabs_side: 'top',
    tabs: 'pinned',
    tabs_width: 248,
    sleep_after_minutes: 30,
    sleep_workspace_minutes: 10,
    ram_on: true,
    ram_gb: 1.5,
    ram_hard: false,
    cpu_on: false,
    cpu_pct: 25,
    cpu_hard: false,
    net_on: false,
    net_speed: 4,
    search: 'google.com',
    prefixes: [['gh', 'github.com'], ['mdn', 'developer.mozilla.org'], ['cr', 'crates.io'], ['yt', 'youtube.com']],
    keys: {},
    keys_off: [],
    marks_pinned: false,
    rail_side: 'right',
    home_tiles: true,
    home_stats: true,
    home_count: 8,
    home_hide: [],
    notify: true,
    shield: true,
    offer_pass: true,
    xray_grade: true,
  };

  const STRIP = lay === 1 || lay === 4 ? 84 : 44;

  const ACTIONS = [
    ['bar', 'Command bar', 'Ctrl+KeyK'],
    ['address', 'Edit the address', 'Ctrl+KeyL'],
    ['newtab', 'New tab', 'Alt+KeyT'],
    ['close', 'Close tab', 'Alt+KeyW'],
    ['reopen', 'Reopen closed tab', 'Alt+Shift+KeyT'],
    ['next', 'Next tab', 'Alt+ArrowDown'],
    ['prev', 'Previous tab', 'Alt+ArrowUp'],
    ['split', 'Split view', 'Alt+KeyS'],
    ['other', 'Focus the other pane', 'Alt+KeyO'],
    ['narrow', 'Shrink the left pane', 'Alt+BracketLeft'],
    ['widen', 'Grow the left pane', 'Alt+BracketRight'],
    ['tabsvis', 'Show or hide tabs', 'Alt+KeyB'],
    ['pin', 'Pin tab', 'Alt+KeyP'],
    ['reload', 'Reload page', 'Alt+KeyR'],
    ['sleep', 'Sleep other tabs', 'Alt+KeyZ'],
    ['fill', 'Fill password', 'Alt+KeyL'],
    ['private', 'Private window', 'Alt+KeyN'],
    ['limits', 'Limits panel', 'Alt+KeyG'],
    ['exts', 'Extensions', 'Alt+KeyX'],
    ['settings', 'Settings', 'Alt+Comma'],
    ['marks', 'Keep bookmarks visible', 'Alt+KeyM'],
    ['back', 'Back', 'Alt+ArrowLeft'],
    ['fwd', 'Forward', 'Alt+ArrowRight'],
    ['ws', 'Switch workspace', 'Alt+Digit'],
    ['devtools', 'Nisli DevTools', 'F12'],
    ['picker', 'Pick an element', 'Ctrl+Shift+KeyC'],
    ['forge', 'Open Forge', 'Ctrl+Shift+KeyF'],
    ['stockdev', 'Chromium DevTools (fallback)', 'Ctrl+Shift+Alt+KeyI'],
  ];

  const KEY_NAMES = { Comma: ',', Period: '.', BracketLeft: '[', BracketRight: ']', ArrowDown: 'Down', ArrowUp: 'Up', ArrowLeft: 'Left', ArrowRight: 'Right', Slash: '/', Backslash: '\\', Minus: '-', Equal: '=', Semicolon: ';', Quote: "'", Backquote: '`', Digit: '1 to 9' };
  const MOD_CODES = ['ControlLeft', 'ControlRight', 'AltLeft', 'AltRight', 'ShiftLeft', 'ShiftRight', 'MetaLeft', 'MetaRight'];
  const comboOf = id => (id in S.cfg.keys ? S.cfg.keys[id] : (ACTIONS.find(a => a[0] === id) || [])[2] || '');
  const keyOn = id => !S.cfg.keys_off.includes(id);
  const comboText = c => (c ? c.split('+').map(p => KEY_NAMES[p] || p.replace(/^Key|^Digit|^Numpad/, '')).join(' ') : 'None');
  const keyHint = id => (keyOn(id) && comboOf(id) ? comboText(comboOf(id)) : '');
  const modsOf = e => (e.ctrlKey || e.metaKey ? 'Ctrl+' : '') + (e.altKey ? 'Alt+' : '') + (e.shiftKey ? 'Shift+' : '');

  const FRAG = `
precision highp float;
uniform vec2 uRes;
uniform float uTime;
uniform vec3 uFog;
uniform vec3 uDeep;
uniform vec3 uWarm;
uniform vec3 uLamp;
uniform vec3 uMouse;
uniform vec3 uBar;
uniform float uThick;
uniform float uRail;
uniform float uRailW;
uniform float uMist;
uniform float uFront;
uniform float uSide;
uniform vec3 uShore;
uniform vec4 uRing;

float hash(vec2 p) {
  p = fract(p * vec2(123.34, 456.21));
  p += dot(p, p + 45.32);
  return fract(p.x * p.y);
}

float noise(vec2 p) {
  vec2 i = floor(p);
  vec2 f = fract(p);
  vec2 u = f * f * (3. - 2. * f);
  return mix(mix(hash(i), hash(i + vec2(1., 0.)), u.x), mix(hash(i + vec2(0., 1.)), hash(i + vec2(1., 1.)), u.x), u.y);
}

float fbm(vec2 p) {
  float v = 0.;
  float a = .5;
  mat2 m = mat2(1.6, 1.2, -1.2, 1.6);
  for (int i = 0; i < 5; i++) {
    v += a * noise(p);
    p = m * p;
    a *= .5;
  }
  return v;
}

float field(vec2 p, float t) {
  vec2 q = vec2(fbm(p + vec2(0., t * .05)), fbm(p + vec2(5.2, 1.3) - vec2(t * .04, 0.)));
  vec2 r = vec2(fbm(p + 3. * q + vec2(1.7, 9.2) + t * .03), fbm(p + 3. * q + vec2(8.3, 2.8) - t * .025));
  return fbm(p + 2.6 * r);
}

float glow(vec2 uv, vec2 c, vec2 a, float r) {
  vec2 d = (uv - c) * a;
  return exp(-dot(d, d) / r);
}

void main() {
  vec2 uv = gl_FragCoord.xy / uRes;
  uv.y = 1. - uv.y;
  float asp = uRes.x / uRes.y;
  vec2 a = vec2(asp, 1.);
  vec2 p = uv * a * 1.7;
  vec2 bc = uBar.xy * a * 1.7;
  p = mix(p, bc + (p - bc) * .78, uBar.z);
  float d = field(p, uTime);
  float fog = smoothstep(.22, .82, d);
  float scatter = .3 + 1.15 * fog;
  float lamp = glow(uv, uLamp.xy, a, .004) * 1.2 + glow(uv, uLamp.xy, a, .05) * .5;
  float bar = glow(uv, uBar.xy, a * vec2(.55, 1.), .16) * uBar.z;
  float mouse = glow(uv, uMouse.xy, a, .035) * uMouse.z;
  vec3 light = uWarm * lamp * uLamp.z * scatter * .55 + uWarm * bar * scatter * .32 + uFog * mouse * scatter * .28;
  float grain = (hash(gl_FragCoord.xy + fract(uTime) * 91.7) - .5) * .022;
  if (uFront < .5) {
    vec3 col = mix(uDeep, uFog, clamp(fog * .82 * uMist, 0., 1.));
    col += light * uMist + grain;
    gl_FragColor = vec4(col, 1.);
  } else {
    float edge = uRailW * 1.3 + (d - .5) * mix(.16, .07, uSide);
    float rail = uRail * (1. - smoothstep(edge * .35, edge, mix(uv.x, uv.y, uSide))) * .93;
    float cloud = uBar.z * (.26 + .62 * (1. - smoothstep(0., .8, length((uv - uBar.xy) * a * vec2(.7, 1.))))) * (.62 + .66 * fog);
    float thick = uThick * (.74 + .5 * fog);
    float ringD = abs(length((uv - uRing.xy) * a) - uRing.z);
    float ring = uRing.w * (1. - smoothstep(0., .06, ringD)) * (.45 + fog);
    float shoreEdge = uShore.y * 1.3 + (d - .5) * .16;
    float shore = uShore.x * (1. - smoothstep(shoreEdge * .35, shoreEdge, mix(uv.x, 1. - uv.x, uShore.z))) * .93;
    float alpha = clamp(max(max(max(rail, shore), cloud), thick) + ring * .55, 0., 1.);
    vec3 col = mix(uDeep * 1.5, uFog, clamp(.22 + .5 * fog + .25 * uThick, 0., 1.)) + light + uWarm * ring * .7 + grain;
    gl_FragColor = vec4(col * alpha, alpha);
  }
}`;

  const root = document.documentElement;
  const body = document.body;
  const railEl = $('#rail');
  const railHead = $('#railHead');
  const railBody = $('#railBody');
  const pinsEl = $('#pins');
  const tabsEl = $('#tabs');
  const stage = $('#stage');
  const panes = { a: $('#paneA'), b: $('#paneB') };
  const barEl = $('#bar');
  const q = $('#q');
  const results = $('#results');
  const vaultEl = $('#vault');
  const hint = $('#hint');
  const place = $('#place');
  const side = $('#side');
  const quick = $('#quick');
  if (lay) body.classList.add('lay', 'lay-' + lay);
  if (lay === 1 || lay === 4) body.classList.add('lay-rows');
  if (lay > 1) body.classList.add('lay-side');

  let uid = 0;

  const siteName = host => (SITES[host] ? SITES[host][0] : host);

  function describe(spec) {
    if (typeof spec === 'string') spec = { url: spec };
    const url = (spec.url || '').replace(/^https?:\/\//, '').replace(/\/+$/, '');
    const base = { url, q: spec.q || '', engine: spec.engine || '' };
    if (!url) return { ...base, host: '', title: 'New tab', kind: 'blank', tone: 'glass', hue: 212, letter: '' };
    if (url === 'nisli://settings') return { ...base, host: 'nisli', title: 'Settings', kind: 'settings', tone: 'own', hue: 36, letter: 'N' };
    const host = url.split(/[/?#]/)[0].replace(/^www\./, '');
    const path = url.slice(url.indexOf(host) + host.length).split(/[?#]/)[0];
    const site = SITES[host];
    const h = hash(host);
    const name = siteName(host);
    const kind = spec.kind || (site ? site[1] : ['docs', 'feed', 'video', 'table'][h % 4]);
    const tone = kind === 'search' ? 'light' : site ? site[2] : h % 3 ? 'light' : 'dark';
    let tail = path.split('/').filter(Boolean).pop() || '';
    try {
      tail = decodeURIComponent(tail);
    } catch (e) {
      tail = '';
    }
    tail = tail.replace(/[-_]+/g, ' ');
    const title = spec.title || (kind === 'search' ? `${spec.q} - ${spec.engine}` : tail ? `${cap(tail)} - ${name}` : name);
    const letter = (host.replace(/^(docs|developer|create|accounts|devforum)\./, '')[0] || '?').toUpperCase();
    return { ...base, host, title, kind, tone, hue: h % 360, letter };
  }

  function makeTab(spec, extra) {
    return Object.assign({ id: 't' + ++uid, pinned: false, asleep: false, muted: false, backs: [], fwds: [], adblock: true, rev: 0, loading: false, last: now() }, describe(spec), extra);
  }

  function mkSpace(name, off, urls, pins, asleep, icon = 'layers') {
    const tabs = [...pins.map(u => makeTab(u, { pinned: true, asleep })), ...urls.map(u => makeTab(u, { asleep }))];
    const first = tabs[pins.length] || tabs[0];
    return { name, off, icon, tabs, a: first.id, b: null, focus: 'a', ratio: 0.5, left: now() };
  }

  const S = {
    ws: 0,
    priv: null,
    pinned: false,
    peek: false,
    shore: false,
    closed: [],
    cfg: { ...DEFAULTS, prefixes: DEFAULTS.prefixes.map(p => [...p]) },
    tries: 0,
    locks: 0,
    lockUntil: 0,
    barUsed: false,
    cpu: 0,
    cpuRaw: 0,
    setSec: 'look',
    preview: null,
    exts: ['7TV', 'BetterTTV', 'Dark Reader', 'Return YouTube Dislike', 'RoGold', 'CS2 Trader', 'Tampermonkey', 'ColorZilla'].map((name, i) => ({ name, on: i !== 7, hue: (i * 47 + 20) % 360 })),
    history: [
      { title: 'Spring animations - MDN', spec: 'developer.mozilla.org/spring-animations' },
      { title: 'Wgpu - Docs.rs', spec: 'docs.rs/wgpu' },
      { title: 'Tokio - crates.io', spec: 'crates.io/tokio' },
      { title: 'Rust - GitHub', spec: 'github.com/rust-lang/rust' },
    ],
    spaces: [
      mkSpace('Build', 0, ['acme-shop.test', '', 'github.com/nisli/nisli', 'docs.rs/cef', 'developer.mozilla.org/Web-Animations-API', 'localhost:5173', { url: 'accounts.example.com', title: 'Sign in' }], ['crates.io'], false, 'hammer'),
      mkSpace('Clients', -44, ['create.roblox.com/dashboard', 'devforum.roblox.com/latest', 'discord.com/channels'], [], true, 'briefcase'),
      mkSpace('Chill', 56, ['youtube.com', 'twitch.tv/directory', 'csfloat.com/search'], [], true, 'gamepad-2'),
    ],
  };

  const sp = () => S.priv || S.spaces[S.ws];
  const allSpaces = () => (S.priv ? [...S.spaces, S.priv] : S.spaces);
  const tabOf = id => {
    for (const w of allSpaces()) {
      const t = w.tabs.find(t => t.id === id);
      if (t) return t;
    }
    return null;
  };
  const active = () => {
    const w = sp();
    return tabOf(w.focus === 'b' && w.b ? w.b : w.a);
  };
  const M = () => (reduce ? 0.01 : S.cfg.motion);
  const theme = () => THEMES.find(t => t.id === (S.preview || S.cfg.theme)) || THEMES[0];
  const hueOf = w => theme().hue + w.off * theme().spread;
  const topTabs = () => !!lay || S.cfg.tabs_side === 'top';

  const F = { hue: 212, fs: 0.28, fl: 0.69, ds: 0.36, dl: 0.1, lamp: [0.012, 0.2, 0], mouse: [0.5, 0.5, 0], bar: [0.5, 0.2, 0], thick: 1, rail: 0, shore: 0, ring: [0.5, 0.5, 0, 0] };
  const T = { hue: 212, fs: 0.28, fl: 0.69, ds: 0.36, dl: 0.1, lamp: [0.012, 0.2, 0.8], mouse: [0.5, 0.5, 0], bar: [0.5, 0.2, 0], thick: 1, rail: 0, shore: 0 };

  function makeFog(canvas, front) {
    const gl = canvas.getContext('webgl', { alpha: front, premultipliedAlpha: true, antialias: false });
    if (!gl) return null;
    const shader = (type, src) => {
      const s = gl.createShader(type);
      gl.shaderSource(s, src);
      gl.compileShader(s);
      return gl.getShaderParameter(s, gl.COMPILE_STATUS) ? s : null;
    };
    const vs = shader(gl.VERTEX_SHADER, 'attribute vec2 p;void main(){gl_Position=vec4(p,0.,1.);}');
    const fs = shader(gl.FRAGMENT_SHADER, FRAG);
    if (!vs || !fs) return null;
    const prog = gl.createProgram();
    gl.attachShader(prog, vs);
    gl.attachShader(prog, fs);
    gl.linkProgram(prog);
    if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) return null;
    gl.useProgram(prog);
    gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
    const loc = gl.getAttribLocation(prog, 'p');
    gl.enableVertexAttribArray(loc);
    gl.vertexAttribPointer(loc, 2, gl.FLOAT, false, 0, 0);
    const u = {};
    for (const n of ['uRes', 'uTime', 'uFog', 'uDeep', 'uWarm', 'uLamp', 'uMouse', 'uBar', 'uThick', 'uRail', 'uRailW', 'uMist', 'uFront', 'uSide', 'uShore', 'uRing']) u[n] = gl.getUniformLocation(prog, n);
    gl.uniform1f(u.uFront, front ? 1 : 0);
    return { gl, u, canvas };
  }

  function drawFog(f, t) {
    const { gl, u, canvas } = f;
    const w = Math.max(2, Math.round(innerWidth * SCALE));
    const h = Math.max(2, Math.round(innerHeight * SCALE));
    if (canvas.width !== w || canvas.height !== h) {
      canvas.width = w;
      canvas.height = h;
      gl.viewport(0, 0, w, h);
    }
    gl.uniform2f(u.uRes, w, h);
    gl.uniform1f(u.uTime, t);
    gl.uniform3fv(u.uFog, hsl(F.hue, F.fs, F.fl));
    gl.uniform3fv(u.uDeep, hsl(F.hue, F.ds, F.dl));
    gl.uniform1f(u.uSide, topTabs() ? 1 : 0);
    gl.uniform3fv(u.uWarm, hex(accentNow()));
    gl.uniform3fv(u.uLamp, F.lamp);
    gl.uniform3fv(u.uMouse, F.mouse);
    gl.uniform3fv(u.uBar, F.bar);
    gl.uniform1f(u.uThick, F.thick);
    gl.uniform1f(u.uRail, F.rail);
    gl.uniform1f(u.uRailW, topTabs() ? (STRIP * 1.25) / innerHeight : S.cfg.tabs_width / innerWidth);
    gl.uniform1f(u.uMist, S.cfg.mist);
    gl.uniform3f(u.uShore, F.shore, (lay > 1 ? 232 : 250) / innerWidth, lay > 1 ? (S.cfg.rail_side === 'left' ? 0 : 1) : topTabs() ? 0 : 1);
    gl.uniform4fv(u.uRing, F.ring);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
  }

  let back = null;
  let front = null;
  let frontOn = false;
  let lastFrame = performance.now();
  let frameNo = 0;

  const nextFrame = shot ? f => setTimeout(() => f(performance.now()), 16) : f => requestAnimationFrame(f);

  function frame(ms) {
    nextFrame(frame);
    if (document.hidden) {
      lastFrame = ms;
      return;
    }
    const dt = Math.min(0.05, (ms - lastFrame) / 1000);
    lastFrame = ms;
    const k = r => 1 - Math.exp((-dt * r) / M());
    let busy = false;
    const ease = (obj, key, target, rate) => {
      const d = target - obj[key];
      if (Math.abs(d) > 0.0006) {
        obj[key] += d * k(rate);
        busy = true;
      } else {
        obj[key] = target;
      }
    };
    const on = tabEls.get((active() || {}).id);
    if (on && on.isConnected) {
      const r = $('.fav', on).getBoundingClientRect();
      T.lamp[0] = (r.left + r.width / 2) / innerWidth;
      T.lamp[1] = (r.top + r.height / 2) / innerHeight;
    }
    T.lamp[2] = S.pinned || S.peek ? 1 : 0.7;
    for (let i = 0; i < 3; i++) {
      ease(F.lamp, i, T.lamp[i], 12);
      ease(F.mouse, i, T.mouse[i], i < 2 ? 8 : 4);
      ease(F.bar, i, T.bar[i], i < 2 ? 40 : T.bar[2] > F.bar[2] ? 8 : 14);
    }
    for (const key of ['fs', 'fl', 'ds', 'dl']) ease(F, key, T[key], 4);
    ease(F, 'thick', T.thick, T.thick > F.thick ? 11 : 4.5);
    ease(F, 'rail', T.rail, T.rail > F.rail ? 9 : 14);
    ease(F, 'shore', T.shore, T.shore > F.shore ? 9 : 14);
    const dh = ((T.hue - F.hue + 540) % 360) - 180;
    if (Math.abs(dh) > 0.05) {
      F.hue += dh * k(5);
      busy = true;
    } else {
      F.hue = T.hue;
    }
    if (F.ring[3] > 0.003) {
      F.ring[2] += (dt * 0.95) / M();
      F.ring[3] *= Math.exp((-dt * 3) / M());
      busy = true;
    } else {
      F.ring[3] = 0;
    }
    frameNo++;
    const time = reduce ? 12.3 : ms / 1000;
    if (back && (busy || frameNo % 2 === 0)) drawFog(back, time);
    if (front) {
      const need = F.bar[2] > 0.004 || F.thick > 0.004 || F.rail > 0.004 || F.shore > 0.004 || F.ring[3] > 0.004;
      if (need !== frontOn) {
        frontOn = need;
        front.canvas.style.display = need ? 'block' : 'none';
      }
      if (need) drawFog(front, time);
    }
  }

  function syncRail() {
    body.classList.toggle('tabs-top', topTabs());
    body.classList.toggle('pinned', S.pinned);
    body.classList.toggle('rail-open', S.pinned || S.peek);
    T.rail = S.peek && !S.pinned ? 1 : 0;
  }

  let hovering = false;
  let leaveTimer = 0;
  let flashTimer = 0;

  function peek(on) {
    if (S.peek === on) return;
    S.peek = on;
    syncRail();
  }

  function flash(ms = 1300) {
    if (S.pinned) return;
    peek(true);
    clearTimeout(flashTimer);
    flashTimer = setTimeout(() => {
      if (!hovering) peek(false);
    }, ms);
  }

  function toggleRail() {
    setCfg({ tabs: S.pinned ? 'peek' : 'pinned' });
  }

  function wake(t) {
    if (t.asleep) {
      t.asleep = false;
      t.loading = true;
      t.rev++;
    }
  }

  function show(id, slot) {
    const w = sp();
    const t = tabOf(id);
    if (!t) return;
    if (w.b && (id === w.a || id === w.b)) {
      w.focus = id === w.a ? 'a' : 'b';
    } else {
      slot = slot || (w.b ? w.focus : 'a');
      w[slot] = id;
      w.focus = slot;
    }
    wake(t);
    t.last = now();
    budget();
    render();
  }

  function remember(t) {
    if (S.priv || !t.url || t.url.startsWith('nisli://')) return;
    const spec = { url: t.url, kind: t.kind, q: t.q, engine: t.engine, title: t.title };
    S.history = [{ title: t.title, spec }, ...S.history.filter(h => (h.spec.url || h.spec) !== t.url)].slice(0, 40);
  }

  function go(spec, mode = 'here') {
    const w = sp();
    let t = active();
    if (mode !== 'here' || !t) {
      const n = makeTab(spec, { loading: true });
      w.tabs.splice(w.tabs.indexOf(t) + 1, 0, n);
      if (mode === 'split') {
        const slot = w.b ? (w.focus === 'a' ? 'b' : 'a') : 'b';
        w[slot] = n.id;
        w.focus = slot;
      } else {
        w[w.b ? w.focus : 'a'] = n.id;
      }
      t = n;
      flash();
    } else {
      if (t.url) t.backs.push(specOf(t));
      t.fwds = [];
      Object.assign(t, describe(spec));
      t.rev++;
      t.loading = true;
      t.asleep = false;
      t.last = now();
    }
    remember(t);
    budget();
    render();
  }

  function specOf(t) {
    return { url: t.url, kind: t.kind, q: t.q, engine: t.engine, title: t.title };
  }

  function hop(d) {
    const t = active();
    if (!t) return;
    const from = d < 0 ? t.backs : t.fwds;
    if (!from.length) return;
    (d < 0 ? t.fwds : t.backs).push(specOf(t));
    Object.assign(t, describe(from.pop()));
    t.rev++;
    t.loading = true;
    render();
  }

  function openInternal(url, mode) {
    const w = sp();
    const have = w.tabs.find(t => t.url === url);
    if (!have) return go(url, mode);
    if (have.id === w.a || have.id === w.b) return show(have.id);
    if (mode === 'split') {
      const slot = w.b ? (w.focus === 'a' ? 'b' : 'a') : 'b';
      w[slot] = have.id;
      w.focus = slot;
      have.last = now();
      wake(have);
      render();
    } else {
      show(have.id);
    }
  }

  function newTab() {
    const w = sp();
    const n = makeTab('');
    w.tabs.splice(w.tabs.indexOf(active()) + 1, 0, n);
    w[w.b ? w.focus : 'a'] = n.id;
    render();
    openBar();
  }

  function closeTab(id) {
    const w = sp();
    const i = w.tabs.findIndex(t => t.id === id);
    if (i < 0) return;
    const [t] = w.tabs.splice(i, 1);
    if (t.url && !S.priv) S.closed.push({ url: t.url, kind: t.kind, q: t.q, engine: t.engine, title: t.title });
    if (w.b === id) {
      w.b = null;
      w.focus = 'a';
    } else if (w.a === id) {
      if (w.b) {
        w.a = w.b;
        w.b = null;
        w.focus = 'a';
      } else {
        let next = w.tabs[i] || w.tabs[i - 1];
        if (!next) {
          next = makeTab('');
          w.tabs.push(next);
        }
        w.a = next.id;
        wake(next);
        next.last = now();
      }
    }
    flash();
    render();
  }

  function reopen() {
    const spec = S.closed.pop();
    if (!spec) return toast('No closed tabs to reopen');
    go(spec, 'tab');
  }

  function toggleSplit() {
    const w = sp();
    if (w.b) {
      if (w.focus === 'b') w.a = w.b;
      w.b = null;
      w.focus = 'a';
      render();
      return;
    }
    let t = w.tabs.filter(x => x.id !== w.a).sort((x, y) => y.last - x.last)[0];
    if (!t) {
      t = makeTab('');
      w.tabs.push(t);
    }
    w.b = t.id;
    w.focus = 'b';
    wake(t);
    t.last = now();
    budget();
    render();
    if (!t.url) openBar();
  }

  function focusOther() {
    const w = sp();
    if (!w.b) return;
    w.focus = w.focus === 'a' ? 'b' : 'a';
    render();
  }

  function resize(d) {
    const w = sp();
    if (!w.b) return;
    w.ratio = clamp(w.ratio + d, 0.22, 0.78);
    render();
  }

  function togglePin(id) {
    const w = sp();
    const t = tabOf(id);
    if (!t || !t.url) return;
    w.tabs.splice(w.tabs.indexOf(t), 1);
    t.pinned = !t.pinned;
    w.tabs.splice(w.tabs.filter(x => x.pinned).length, 0, t);
    flash();
    render();
  }

  function reload() {
    const t = active();
    if (!t) return;
    t.rev++;
    t.loading = true;
    render();
  }

  function step(d) {
    const w = sp();
    const i = w.tabs.indexOf(active());
    const t = w.tabs[(i + d + w.tabs.length) % w.tabs.length];
    if (!t) return;
    flash();
    show(t.id);
  }

  function sleepOthers() {
    const w = sp();
    let n = 0;
    for (const t of w.tabs) {
      if (t.asleep || t.id === w.a || t.id === w.b || !t.url) continue;
      t.asleep = true;
      n++;
    }
    flash(1800);
    render();
    toast(n ? `${n} ${n === 1 ? 'tab' : 'tabs'} put to sleep` : 'Every other tab is already asleep');
  }

  function toggleAdblock() {
    const t = active();
    if (!t || !t.host || t.host === 'nisli') return;
    t.adblock = !t.adblock;
    t.rev++;
    t.loading = true;
    render();
    toast(`Adblock ${t.adblock ? 'on' : 'off'} for ${t.host}`);
  }

  function enter(w) {
    const t = tabOf(w.focus === 'b' && w.b ? w.b : w.a);
    if (t) {
      wake(t);
      t.last = now();
    }
  }

  function switchWs(i) {
    if (!S.spaces[i] || (i === S.ws && !S.priv)) return;
    const dir = S.priv || i > S.ws ? 1 : -1;
    travel(() => {
      sp().left = now();
      S.priv = null;
      S.ws = i;
      enter(sp());
      budget();
    }, dir);
  }

  function newWs(name, icon = 'layers', off = ((S.spaces.length * 67) % 160) - 80) {
    S.spaces.push(mkSpace(name.slice(0, 18), off, [''], [], false, icon));
    switchWs(S.spaces.length - 1);
  }

  const wsHue = w => Math.round(((hueOf(w) % 360) + 360) % 360);
  const wsChip = w => `<span class="wq" style="--wh:${wsHue(w)}">${lu(w.icon || 'layers')}</span>`;

  function moveWs(i, d) {
    const j = i + d;
    if (!S.spaces[i] || !S.spaces[j]) return;
    const cur = S.spaces[S.ws];
    [S.spaces[i], S.spaces[j]] = [S.spaces[j], S.spaces[i]];
    S.ws = S.spaces.indexOf(cur);
    render();
  }

  function deleteWs(i) {
    const w = S.spaces[i];
    if (!w) return;
    if (S.spaces.length < 2) return toast('The last workspace has to stay');
    const drop = () => {
      for (const t of w.tabs) if (t.url) S.closed.push({ url: t.url, kind: t.kind, q: t.q, engine: t.engine, title: t.title });
      const cur = S.spaces[S.ws];
      S.spaces.splice(i, 1);
      S.ws = cur === w ? Math.min(i, S.spaces.length - 1) : S.spaces.indexOf(cur);
    };
    if (i === S.ws && !S.priv) {
      travel(() => {
        drop();
        enter(sp());
        budget();
      }, -1);
    } else {
      drop();
      render();
    }
    toast(`${w.name} deleted. Reopen closed tab brings its tabs back`);
  }

  function moveTab(id, i) {
    const t = tabOf(id);
    const to = S.spaces[i];
    if (!t || !to || to === sp()) return;
    closeTab(id);
    if (t.url && !S.priv) S.closed.pop();
    t.pinned = false;
    to.tabs.push(t);
    render();
    toast(`${t.title} moved to ${to.name}`);
  }

  function wsMenu(i, x, y) {
    const w = S.spaces[i];
    if (!w) return;
    const flat = S.cfg.rail_side === 'row' || lay < 2;
    openCtx(
      [
        ['Edit name and icon', '', () => openWsEdit(i)],
        [flat ? 'Move left' : 'Move up', '', () => moveWs(i, -1), i === 0],
        [flat ? 'Move right' : 'Move down', '', () => moveWs(i, 1), i === S.spaces.length - 1],
        ['Put its tabs to sleep', '', () => {
          for (const t of w.tabs) if (t.url && !t.pinned && !(w === sp() && (t.id === w.a || t.id === w.b))) t.asleep = true;
          render();
        }],
        '-',
        ['Delete workspace', '', () => deleteWs(i), S.spaces.length < 2],
      ],
      x,
      y,
    );
  }

  const TINTS = [-80, -44, -20, 0, 28, 56, 80];
  const wse = { i: -1, icon: 'layers', off: 0, el: null };
  const tintHue = off => Math.round((((theme().hue + off * theme().spread) % 360) + 360) % 360);

  function paintWsEdit() {
    const n = wse.el;
    $('.wse-ic', n).innerHTML = `<span class="wq" style="--wh:${tintHue(wse.off)}">${lu(wse.icon)}</span>`;
    n.querySelectorAll('[data-ic]').forEach(b => b.classList.toggle('on', b.dataset.ic === wse.icon));
    n.querySelectorAll('[data-off]').forEach(b => b.classList.toggle('on', Number(b.dataset.off) === wse.off));
  }

  function openWsEdit(i = -1, anchor) {
    closeCtx();
    closePanel();
    if (!wse.el) {
      const n = el('div', 'wse');
      n.id = 'wsEdit';
      n.setAttribute('role', 'dialog');
      n.innerHTML = `<h2></h2><div class="wse-top"><span class="wse-ic"></span><input id="wseName" maxlength="18" placeholder="Name" spellcheck="false" autocomplete="off" aria-label="Workspace name"></div><h3>Icon</h3><div class="wse-grid">${window.NISLI_SPACE_ICONS.map(k => `<button type="button" data-ic="${k}" aria-label="${k.replace(/-/g, ' ')}">${lu(k)}</button>`).join('')}</div><h3>Fog tint</h3><div class="wse-tints"></div><div class="wse-foot"><button type="button" class="wse-del" data-del>${lu('trash-2')}Delete</button><button type="button" class="wse-ok" data-ok></button></div>`;
      body.append(n);
      wse.el = n;
      n.addEventListener('click', e => {
        const ic = e.target.closest('[data-ic]');
        const tn = e.target.closest('[data-off]');
        if (ic) wse.icon = ic.dataset.ic;
        else if (tn) wse.off = Number(tn.dataset.off);
        else if (e.target.closest('[data-ok]')) return saveWsEdit();
        else if (e.target.closest('[data-del]')) {
          const k = wse.i;
          closeWsEdit();
          return deleteWs(k);
        } else return;
        paintWsEdit();
      });
      n.addEventListener('keydown', e => {
        if (e.key === 'Enter') saveWsEdit();
        else if (e.key === 'Escape') closeWsEdit();
        e.stopPropagation();
      });
      addEventListener('pointerdown', e => {
        if (wse.el.classList.contains('open') && !e.target.closest('#wsEdit, [data-newws], [data-wsedit], [data-spedit], [data-spnew], #ctx')) closeWsEdit();
      }, true);
    }
    const n = wse.el;
    const w = S.spaces[i];
    if (anchor && !anchor.getClientRects().length) anchor = null;
    wse.i = w ? i : -1;
    wse.icon = w ? w.icon || 'layers' : window.NISLI_SPACE_ICONS[(S.spaces.length * 5 + 4) % window.NISLI_SPACE_ICONS.length];
    wse.off = w ? w.off : TINTS[(S.spaces.length * 3) % TINTS.length];
    $('h2', n).textContent = w ? 'Edit workspace' : 'New workspace';
    $('[data-ok]', n).textContent = w ? 'Save' : 'Create';
    $('[data-del]', n).hidden = !w || S.spaces.length < 2;
    $('.wse-tints', n).innerHTML = [...new Set(w ? [...TINTS, w.off] : TINTS)]
      .sort((a, b) => a - b)
      .map(o => `<button type="button" data-off="${o}" style="--wh:${tintHue(o)}" aria-label="Tint ${o}"></button>`)
      .join('');
    $('#wseName', n).value = w ? w.name : '';
    paintWsEdit();
    n.classList.add('open');
    const r = anchor ? anchor.getBoundingClientRect() : { left: innerWidth / 2 - 152, right: innerWidth / 2 + 152, top: 150, bottom: 150 };
    const wd = n.offsetWidth;
    const ht = n.offsetHeight;
    let x;
    let y;
    if (anchor && r.top < 150 && r.height < 60) {
      x = clamp(r.left, 8, innerWidth - wd - 8);
      y = r.bottom + 8;
    } else {
      x = r.right + 12 + wd > innerWidth - 8 ? r.left - wd - 12 : r.right + 12;
      if (!anchor || x < 8) x = clamp(r.left, 8, innerWidth - wd - 8);
      y = anchor ? r.top - 14 : r.top;
    }
    n.style.left = x + 'px';
    n.style.top = clamp(y, 8, Math.max(8, innerHeight - ht - 8)) + 'px';
    n.getAnimations().forEach(a => a.cancel());
    n.animate([{ opacity: 0, filter: 'blur(10px)', transform: 'translateY(-6px) scale(.97)' }, { opacity: 1, filter: 'blur(0px)', transform: 'none' }], { duration: 240 * M(), easing: OUT });
    setTimeout(() => $('#wseName', n).focus({ preventScroll: true }), 30);
  }

  function closeWsEdit() {
    if (wse.el) wse.el.classList.remove('open');
  }

  function saveWsEdit() {
    const name = $('#wseName', wse.el).value.trim().slice(0, 18);
    const w = S.spaces[wse.i];
    closeWsEdit();
    if (!w) return newWs(name || 'Workspace', wse.icon, wse.off);
    if (name) w.name = name;
    w.icon = wse.icon;
    w.off = wse.off;
    render();
  }

  function togglePrivate() {
    travel(() => {
      if (S.priv) {
        S.priv = null;
      } else {
        sp().left = now();
        const t = makeTab('');
        S.priv = { name: 'Private', off: 80, tabs: [t], a: t.id, b: null, focus: 'a', ratio: 0.5, left: now() };
      }
    }, S.priv ? -1 : 1);
  }

  let ghosts = [];
  let thinTimer = 0;

  function travel(fn, dir = 1) {
    const kind = S.cfg.ws_switch;
    const m = M();
    const fog = kind === 'fog';
    const dur = (fog ? 980 : kind === 'slide' ? 440 : 280) * m;
    const still = fog ? { opacity: 1, transform: 'scale(1)' } : { opacity: 1, filter: 'blur(0px)', transform: 'translateX(0) scale(1)' };
    const away = {
      fog: { opacity: 0, transform: 'scale(1.035)' },
      slide: { opacity: 0, filter: 'blur(5px)', transform: `translateX(${-8 * dir}%) scale(.985)` },
      drift: { opacity: 0, filter: 'blur(5px)', transform: 'translateX(0) scale(.985)' },
    }[kind];
    const from = {
      fog: { opacity: 0, transform: 'scale(.972)' },
      slide: { opacity: 0, filter: 'blur(7px)', transform: `translateX(${10 * dir}%) scale(.985)` },
      drift: { opacity: 0, filter: 'blur(6px)', transform: 'translateX(0) scale(1.015)' },
    }[kind];
    const out = fog ? dur * 0.34 : dur * 0.5;
    ghosts.forEach(g => g.remove());
    ghosts = [];
    stage.getAnimations().forEach(a => a.cancel());
    const r = stage.getBoundingClientRect();
    const g = stage.cloneNode(true);
    g.removeAttribute('id');
    g.querySelectorAll('[id]').forEach(c => c.removeAttribute('id'));
    g.classList.add('ghost');
    Object.assign(g.style, { left: r.left + 'px', top: r.top + 'px', width: r.width + 'px', height: r.height + 'px' });
    body.appendChild(g);
    ghosts.push(g);
    g.animate([still, away], { duration: out, easing: fog ? 'cubic-bezier(.4,0,.6,1)' : 'cubic-bezier(.5,0,.8,.4)', fill: 'forwards' });
    setTimeout(() => g.remove(), out + 30);
    const parts = S.pinned || S.peek ? [railHead, railBody] : [railBody];
    for (const n of parts) {
      n.getAnimations().forEach(a => a.cancel());
      const c = n.cloneNode(true);
      c.removeAttribute('id');
      c.querySelectorAll('[id]').forEach(x => x.removeAttribute('id'));
      c.classList.add('rail-ghost');
      Object.assign(c.style, { left: n.offsetLeft + 'px', top: n.offsetTop + 'px', width: n.offsetWidth + 'px', height: n.offsetHeight + 'px' });
      railEl.appendChild(c);
      ghosts.push(c);
      c.animate([{ opacity: 1 }, { opacity: 0 }], { duration: dur * 0.3, easing: 'ease-in', fill: 'forwards' });
      setTimeout(() => c.remove(), dur * 0.3 + 30);
    }
    fn();
    body.classList.toggle('private', !!S.priv);
    resetRail();
    render();
    if (fog) {
      stage.animate([from, { ...from, offset: 0.5, easing: 'cubic-bezier(.2,.7,.2,1)' }, still], { duration: dur, easing: 'linear' });
    } else {
      stage.animate([from, { ...from, offset: 0.18 }, still], { duration: dur, easing: OUT });
    }
    for (const n of parts) {
      n.animate([{ opacity: 0 }, { opacity: 0, offset: fog ? 0.46 : 0.36 }, { opacity: 1 }], { duration: dur * (fog ? 0.7 : 0.9), easing: OUT });
    }
    clearTimeout(thinTimer);
    if (fog) {
      const w = sp();
      place.innerHTML = `<div class="pl">${lu(w.icon || (S.priv ? 'moon-star' : 'layers'))}<span>${esc(w.name)}</span></div>`;
      place.style.opacity = '1';
      place.firstElementChild.animate(
        [
          { opacity: 0, filter: 'blur(14px)', transform: 'translateY(14px) scale(.96)' },
          { opacity: 1, filter: 'blur(0px)', transform: 'translateY(0) scale(1)', offset: 0.3, easing: 'linear' },
          { opacity: 1, filter: 'blur(0px)', transform: 'translateY(0) scale(1.015)', offset: 0.62, easing: 'cubic-bezier(.4,0,.8,.4)' },
          { opacity: 0, filter: 'blur(12px)', transform: 'translateY(-10px) scale(1.05)' },
        ],
        { duration: dur * 1.02, easing: 'cubic-bezier(.2,.7,.2,1)', fill: 'forwards' },
      );
      T.thick = 1.3;
      thinTimer = setTimeout(() => {
        T.thick = 0;
      }, dur * 0.46);
    }
  }

  function memory() {
    let mb = 380;
    for (const w of allSpaces()) for (const t of w.tabs) mb += t.asleep ? 6 : KIND_MB[t.kind] || 120;
    return mb;
  }

  function budget() {
    if (!S.cfg.ram_on) return;
    const limit = S.cfg.ram_gb * 1024;
    const w = sp();
    let n = 0;
    while (memory() > limit) {
      const pool = allSpaces().flatMap(x => x.tabs.filter(t => !t.asleep && !(x === w && (t.id === w.a || t.id === w.b)) && (S.cfg.ram_hard || !t.pinned)));
      if (!pool.length) break;
      pool.sort((x, y) => x.pinned - y.pinned || x.last - y.last);
      pool[0].asleep = true;
      n++;
    }
    if (n) toast(`${n} ${n === 1 ? 'tab' : 'tabs'} put to sleep to stay under ${S.cfg.ram_gb} GB`);
  }

  const tabEls = new Map();
  const paneKey = { a: null, b: null };
  const paneIdx = { a: 0, b: 0 };
  let railReady = false;

  function resetRail() {
    tabEls.forEach(n => n.remove());
    tabEls.clear();
    pinsEl.replaceChildren();
    tabsEl.replaceChildren();
    paneKey.a = paneKey.b = null;
    railReady = false;
  }

  function buildTabEl(t) {
    const n = el('div', 'tab');
    n.dataset.id = t.id;
    n.setAttribute('role', 'tab');
    const more = el('span', 'more');
    const s = el('span', 's');
    s.innerHTML = ICON.moon;
    const x = el('button', 'x');
    x.type = 'button';
    x.setAttribute('aria-label', 'Close tab');
    x.innerHTML = ICON.x;
    x.addEventListener('click', e => {
      e.stopPropagation();
      closeTab(n.dataset.id);
    });
    const nav = el('span', 'nav');
    for (const [act, label, icon] of [['back', 'Back', ICON.back], ['fwd', 'Forward', ICON.fwd], ['reload', 'Reload', ICON.reload]]) {
      const b = el('button', 'nb');
      b.type = 'button';
      b.dataset.act = act;
      b.setAttribute('aria-label', label);
      b.innerHTML = icon;
      b.addEventListener('pointerdown', e => e.stopPropagation());
      b.addEventListener('click', e => {
        e.stopPropagation();
        if (act === 'reload') reload();
        else hop(act === 'back' ? -1 : 1);
      });
      nav.append(b);
    }
    const addr = el('button', 'addr');
    addr.type = 'button';
    addr.addEventListener('pointerdown', e => e.stopPropagation());
    addr.addEventListener('click', e => {
      e.stopPropagation();
      RUN.address();
    });
    const snd = el('span', 'snd');
    more.append(el('span', 't'), addr, el('span', 'pi'), snd, s, x);
    n.append(nav, el('span', 'fav'), more);
    n.addEventListener('contextmenu', e => {
      e.preventDefault();
      tabMenu(n.dataset.id, e.clientX, e.clientY);
    });
    n.addEventListener('pointerdown', onTabDown);
    n.addEventListener('auxclick', e => {
      if (e.button === 1) closeTab(n.dataset.id);
    });
    return n;
  }

  function renderRail() {
    const w = sp();
    $('#wsName').textContent = w.name;
    $('#wsNote').textContent = S.priv ? 'Nothing is saved' : '';
    const seen = new Set();
    const fresh = [];
    let nextPin = null;
    let nextTab = null;
    let i = w.tabs.length;
    for (const t of [...w.tabs].reverse()) {
      seen.add(t.id);
      let n = tabEls.get(t.id);
      if (!n) {
        n = buildTabEl(t);
        tabEls.set(t.id, n);
        fresh.push(n);
      }
      const on = t.id === (w.focus === 'b' && w.b ? w.b : w.a);
      const slept = n.classList.contains('asleep');
      const loud = t.kind === 'video' && !t.asleep;
      n.className = 'tab' + (t.pinned ? ' pin' : '') + (on ? ' on' : '') + (!on && (t.id === w.a || t.id === w.b) ? ' other' : '') + (w.b && (t.id === w.a || t.id === w.b) ? ' pair' : '') + (t.asleep ? ' asleep' : '') + (loud && t.muted ? ' muted' : loud ? ' audible' : '') + (t.testing ? ' testing' : '');
      n.style.setProperty('--i', i--);
      n.setAttribute('aria-selected', on);
      n.title = t.asleep ? `${t.title} (asleep)` : t.title;
      const fav = $('.fav', n);
      const rest = t.url.slice(t.url.indexOf(t.host) + t.host.length);
      $('.addr', n).innerHTML = t.url ? `<b>${esc(t.host === 'nisli' ? 'nisli://settings' : t.host)}</b><i>${esc(t.host === 'nisli' ? '' : rest)}</i>` : '<i>Search or type a URL</i>';
      $('.addr', n).title = `Edit the address   ${keyHint('address')}`;
      $('.snd', n).innerHTML = t.muted ? ICON.mute : ICON.sound;
      const half = w.b ? (t.id === w.a ? 'panel-left' : t.id === w.b ? 'panel-right' : '') : '';
      const pi = $('.pi', n);
      if (pi.dataset.k !== half) {
        pi.dataset.k = half;
        pi.innerHTML = half ? lu(half) : '';
      }
      $('[data-act="back"]', n).disabled = !t.backs.length;
      $('[data-act="fwd"]', n).disabled = !t.fwds.length;
      $('[data-act="reload"]', n).disabled = !t.url;
      $('[data-act="back"]', n).title = `Back   ${keyHint('back')}`;
      $('[data-act="fwd"]', n).title = `Forward   ${keyHint('fwd')}`;
      $('[data-act="reload"]', n).title = `Reload   ${keyHint('reload')}`;
      if (fav.dataset.host !== t.host + t.letter) {
        fav.dataset.host = t.host + t.letter;
        fav.innerHTML = lay && !t.url ? ICON.search : favInner(t.host, t.letter);
      }
      fav.classList.toggle('real', REAL.has(t.host) || t.host === 'nisli');
      fav.classList.toggle('none', !t.url);
      fav.style.setProperty('--fh', t.hue);
      $('.t', n).textContent = t.title;
      if (railReady && t.asleep && !slept) {
        fav.animate([{ filter: 'brightness(2.2) saturate(1.5)' }, { filter: 'grayscale(.9) opacity(.45)' }], { duration: 900 * M(), easing: 'ease-out' });
      }
      const parent = t.pinned ? pinsEl : tabsEl;
      const next = t.pinned ? nextPin : nextTab;
      if (n.parentNode !== parent || n.nextElementSibling !== next) parent.insertBefore(n, next);
      if (t.pinned) nextPin = n;
      else nextTab = n;
    }
    const cur = active();
    $('[data-nav="back"]').disabled = !cur || !cur.backs.length;
    $('[data-nav="fwd"]').disabled = !cur || !cur.fwds.length;
    $('[data-nav="reload"]').disabled = !cur || !cur.url;
    $('[data-nav="back"]').title = `Back   ${keyHint('back')}`;
    $('[data-nav="fwd"]').title = `Forward   ${keyHint('fwd')}`;
    $('[data-nav="reload"]').title = `Reload   ${keyHint('reload')}`;
    if (lay) {
      const own = cur && cur.host === 'nisli';
      const rest = cur && cur.url ? cur.url.slice(cur.url.indexOf(cur.host) + cur.host.length) : '';
      $('#omText').innerHTML = cur && cur.url ? `<b>${esc(own ? 'nisli://settings' : cur.host)}</b><i>${esc(own ? '' : rest)}</i>` : '<i>Search or type a URL</i>';
      $('#omIcon').innerHTML = own ? ownIcon('omni') : cur && cur.url ? ICON.lock : ICON.search;
      if (window.NisliDev) window.NisliDev.omni(cur);
      $('#omGo').title = `Edit the address   ${keyHint('address')}`;
      const kept = !!cur && !!cur.url && isMarked(cur);
      $('#star').classList.toggle('on', kept);
      $('#star').disabled = !cur || !cur.url || own;
      $('#star').title = kept ? 'Remove this bookmark' : 'Bookmark this page';
    }
    fitTabs();
    $('#newTab').style.setProperty('--i', w.tabs.length + 1);
    $('#railFoot').style.setProperty('--i', w.tabs.length + 2);
    for (const [id, n] of tabEls) {
      if (seen.has(id)) continue;
      tabEls.delete(id);
      n.classList.add('gone');
      const size = topTabs() ? 'maxWidth' : 'height';
      const gap = topTabs() ? 'marginRight' : 'marginBottom';
      n.style.minWidth = '0';
      n.style.overflow = 'hidden';
      n.animate(
        [
          { [size]: (topTabs() ? n.offsetWidth : n.offsetHeight) + 'px', opacity: 1, filter: 'blur(0px)' },
          { [size]: '0px', opacity: 0, filter: 'blur(8px)', [gap]: '-2px' },
        ],
        { duration: 170 * M(), easing: 'ease-in', fill: 'forwards' },
      );
      setTimeout(() => n.remove(), 170 * M() + 20);
    }
    if (railReady) {
      for (const n of fresh) {
        const size = topTabs() ? 'maxWidth' : 'height';
        n.style.minWidth = '0';
        n.style.overflow = 'hidden';
        n.animate(
          [
            { [size]: '0px', opacity: 0, filter: 'blur(8px)' },
            { [size]: topTabs() ? '190px' : '34px', opacity: 1, filter: 'blur(0px)' },
          ],
          { duration: 320 * M(), easing: OUT },
        );
        setTimeout(() => {
          n.style.minWidth = '';
          n.style.overflow = '';
        }, 320 * M() + 20);
      }
    }
    railReady = true;
  }

  function onTabDown(e) {
    if (e.button !== 0 || e.target.closest('.x')) return;
    const n = e.currentTarget;
    const id = n.dataset.id;
    const t = tabOf(id);
    const flat = topTabs();
    const at = ev => (flat ? ev.clientX : ev.clientY);
    const offset = () => (flat ? n.offsetLeft : n.offsetTop);
    const lead = r => (flat ? r.left : r.top);
    const centre = r => (flat ? r.left + r.width / 2 : r.top + r.height / 2);
    const shiftBy = v => (flat ? `translateX(${v}px)` : `translateY(${v}px)`);
    const startY = at(e);
    const startTop = offset();
    let moved = false;
    const place = dy => {
      n.style.transform = shiftBy(dy - (offset() - startTop));
    };
    const near = d => {
      let s = d > 0 ? n.nextElementSibling : n.previousElementSibling;
      while (s && s.classList.contains('gone')) s = d > 0 ? s.nextElementSibling : s.previousElementSibling;
      return s;
    };
    const hop = (o, after, dy) => {
      const before = lead(o.getBoundingClientRect());
      if (after) n.before(o);
      else n.after(o);
      place(dy);
      const shift = before - lead(o.getBoundingClientRect());
      o.animate([{ transform: shiftBy(shift) }, { transform: shiftBy(0) }], { duration: 220 * M(), easing: OUT });
    };
    const move = ev => {
      const dy = at(ev) - startY;
      if (!moved) {
        if (Math.abs(dy) < 5 || !t || t.pinned) return;
        moved = true;
        n.classList.add('drag');
      }
      place(dy);
      const c = centre(n.getBoundingClientRect());
      const nx = near(1);
      const pv = near(-1);
      if (nx && c > centre(nx.getBoundingClientRect())) hop(nx, true, dy);
      if (pv && c < centre(pv.getBoundingClientRect())) hop(pv, false, dy);
    };
    const up = () => {
      removeEventListener('pointermove', move);
      removeEventListener('pointerup', up);
      removeEventListener('pointercancel', up);
      if (!moved) return show(id);
      const from = n.style.transform;
      n.style.transform = '';
      n.classList.remove('drag');
      n.animate([{ transform: from }, { transform: shiftBy(0) }], { duration: 220 * M(), easing: OUT });
      const w = sp();
      const order = [...tabsEl.children].filter(c => !c.classList.contains('gone')).map(c => tabOf(c.dataset.id)).filter(Boolean);
      w.tabs = [...w.tabs.filter(x => x.pinned), ...order];
    };
    addEventListener('pointermove', move);
    addEventListener('pointerup', up);
    addEventListener('pointercancel', up);
  }

  function renderPanes() {
    const w = sp();
    stage.classList.toggle('split', !!w.b);
    panes.a.style.setProperty('--g', w.b ? w.ratio : 1);
    panes.b.style.setProperty('--g', w.b ? 1 - w.ratio : 0);
    panes.a.classList.toggle('focus', w.focus === 'a');
    panes.b.classList.toggle('focus', w.focus === 'b');
    fill('a', w.a);
    fill('b', w.b);
    paintBars();
  }

  function paintBars() {
    const w = sp();
    for (const slot of ['a', 'b']) {
      const bar = $('.pbar', panes[slot]);
      const t = tabOf(w[slot]);
      if (!w.b || !t) {
        bar.replaceChildren();
        continue;
      }
      const own = t.host === 'nisli';
      const rest = t.url ? t.url.slice(t.url.indexOf(t.host) + t.host.length) : '';
      bar.innerHTML = `<button class="pb-go" type="button" data-pb="addr" title="Edit the address">${t.url ? favHTML(t) : `<span class="fav none">${ICON.search}</span>`}<span class="pb-t">${t.url ? `<b>${esc(own ? 'nisli://settings' : t.host)}</b><i>${esc(own ? '' : rest)}</i>` : '<i>New tab</i>'}</span></button><button type="button" data-pb="swap" title="Swap sides" aria-label="Swap sides">${lu('arrow-left-right')}</button><button type="button" data-pb="solo" title="Show only this page" aria-label="Show only this page">${lu('maximize-2')}</button><button type="button" data-pb="shut" title="Take this page out of split view" aria-label="Take this page out of split view">${lu('x')}</button>`;
    }
  }

  function paneAct(slot, act) {
    const w = sp();
    if (!w.b) return;
    if (act === 'addr') {
      w.focus = slot;
      render();
      return RUN.address();
    }
    if (act === 'swap') {
      [w.a, w.b] = [w.b, w.a];
      w.focus = w.focus === 'a' ? 'b' : 'a';
      w.ratio = 1 - w.ratio;
    } else {
      const keep = act === 'solo' ? w[slot] : w[slot === 'a' ? 'b' : 'a'];
      w.a = keep;
      w.b = null;
      w.focus = 'a';
    }
    render();
  }

  function fill(slot, id) {
    const pane = panes[slot];
    const t = id && tabOf(id);
    const naps = t && !t.url ? allSpaces().reduce((sum, x) => sum + x.tabs.filter(y => y.asleep).length, 0) : '';
    const key = t ? `${t.id}|${t.url}|${t.rev}|${naps}` : null;
    if (paneKey[slot] === key) return;
    const swapped = !paneKey[slot] || paneKey[slot].split('|')[0] !== (t && t.id);
    paneKey[slot] = key;
    if (!t) return;
    const idx = sp().tabs.indexOf(t);
    const dir = idx < paneIdx[slot] ? -1 : 1;
    paneIdx[slot] = idx;
    const page = $('.page', pane);
    page.replaceChildren(buildPage(t));
    page.scrollTop = 0;
    snapHome();
    page.getAnimations().forEach(a => a.cancel());
    const slow = t.loading;
    const shift = swapped ? dir * 22 : 0;
    page.animate(
      [
        { opacity: 0, filter: `blur(${slow ? 14 : 8}px)`, transform: `translateY(${shift}px)` },
        { opacity: 1, filter: 'blur(0px)', transform: 'translateY(0)' },
      ],
      { duration: (slow ? 460 : 240) * M(), easing: OUT },
    );
    if (slow) {
      t.loading = false;
      const line = $('.load', pane);
      line.getAnimations().forEach(a => a.cancel());
      line.animate(
        [
          { transform: 'scaleX(0)', opacity: 1 },
          { transform: 'scaleX(.7)', opacity: 1, offset: 0.5 },
          { transform: 'scaleX(1)', opacity: 1, offset: 0.82 },
          { transform: 'scaleX(1)', opacity: 0 },
        ],
        { duration: 700 * M() * (S.cfg.net_on ? clamp(4 / S.cfg.net_speed, 1, 6) : 1), easing: 'cubic-bezier(.3,.7,.2,1)' },
      );
    }
  }

  function buildPage(t) {
    const r = rng(hash(t.url || 'blank'));
    const lines = (n, lo = 42, hi = 96) => Array.from({ length: n }, () => `<i class="sk" style="width:${Math.round(lo + r() * (hi - lo))}%"></i>`).join('');
    const n = el('div', `pg ${t.tone} ${t.kind}`);
    n.style.setProperty('--ph', t.hue);
    const top = `<header class="pg-top"><b class="pg-logo">${esc(t.letter)}</b><span class="pg-host">${esc(t.host)}</span><span class="pg-nav"><i class="sk"></i><i class="sk"></i><i class="sk"></i></span></header>`;
    const name = esc(t.title.split(' - ')[0]);
    if (t.kind === 'blank') {
      const asleep = allSpaces().flatMap(x => x.tabs).filter(x => x.asleep);
      const freed = asleep.reduce((sum, x) => sum + (KIND_MB[x.kind] || 0), 0);
      const tiles = (S.cfg.home_tiles ? MARKS.filter(m => typeof m === 'string' && !S.cfg.home_hide.includes(m)).slice(0, S.cfg.home_count) : []).map(u => {
        const d = describe(u);
        return `<button class="tile" type="button" data-open="${esc(u)}" title="${esc(d.url)}"><span class="disc">${favHTML(d)}</span><span class="nm">${esc(siteName(d.host))}</span></button>`;
      });
      const shield = lu('shield');
      n.innerHTML = `<div class="home"><h1 class="wm">nisli</h1><button class="ask" type="button" data-run="bar">${ICON.search}<span>Type a URL, a search or a command</span><kbd>${esc(keyHint('bar') || 'Ctrl K')}</kbd></button><div class="dial">${tiles.join('')}</div><p class="ledger"${S.cfg.home_stats ? '' : ' hidden'}><span class="stat">${ICON.moon}<b>${asleep.length}</b> ${asleep.length === 1 ? 'tab' : 'tabs'} asleep</span><span class="stat"><b>${freed.toLocaleString('en-US')} MB</b> given back</span><span class="stat">${shield}<b>412</b> trackers stopped</span></p></div>`;
    } else if (t.kind === 'settings') {
      buildSettings(n);
    } else if (t.kind === 'shop' && window.NisliDev) {
      window.NisliDev.page(n, t);
    } else if (t.kind === 'docs') {
      n.innerHTML = `${top}<div class="pg-cols"><nav>${lines(10, 40, 95)}</nav><article><h1>${name}</h1>${lines(4)}<h2>Getting started</h2>${lines(3)}<pre>${lines(4, 30, 78)}</pre><h2>Reference</h2>${lines(6)}</article></div>`;
    } else if (t.kind === 'repo') {
      const files = ['src', 'crates', 'assets', 'Cargo.toml', 'Cargo.lock', 'README.md', 'LICENSE', 'nisli.toml'];
      n.innerHTML = `${top}<div class="pg-main"><h1>${esc(t.url.split('/').slice(1, 3).join(' / ') || t.host)}</h1><div class="files">${files.map(f => `<div><span>${f}</span><i class="sk" style="width:${Math.round(30 + r() * 50)}%"></i></div>`).join('')}</div><h2>README</h2>${lines(7)}</div>`;
    } else if (t.kind === 'video') {
      n.innerHTML = `${top}<div class="tiles">${Array.from({ length: 9 }, () => `<div><div class="thumb" style="--th:${Math.round(r() * 360)}"></div>${lines(2, 45, 92)}</div>`).join('')}</div>`;
    } else if (t.kind === 'feed') {
      n.innerHTML = `${top}<div class="pg-main"><h1>${name}</h1>${Array.from({ length: 7 }, () => `<div class="post"><b style="--th:${Math.round(r() * 360)}"></b><div>${lines(3, 35, 96)}</div></div>`).join('')}</div>`;
    } else if (t.kind === 'table') {
      const labels = ['Today', 'Yesterday', 'This week', 'Last week', 'This month', 'Last month', 'This year', 'All time'];
      n.innerHTML = `${top}<div class="pg-main"><h1>${name}</h1><div class="bars">${Array.from({ length: 28 }, () => `<i style="--bh:${Math.round(18 + r() * 80)}%"></i>`).join('')}</div><div class="rows">${labels.map(l => `<div><span>${l}</span><i class="sk" style="width:${Math.round(20 + r() * 75)}%"></i><b>${Math.round(40 + r() * 9000).toLocaleString('en-US')}</b></div>`).join('')}</div></div>`;
    } else if (t.kind === 'login') {
      n.innerHTML = `${top}<form class="login"><h1>Sign in</h1><label>Username<input class="u" autocomplete="off"></label><label>Password<input class="p" type="password" autocomplete="off"></label><button type="button">Sign in</button><small>Press Alt L to fill this from the vault.</small></form>`;
    } else {
      const hosts = Object.keys(SITES).filter(h => !/localhost|accounts|google/.test(h));
      const words = ['guide', 'reference', 'discussion', 'examples', 'source', 'walkthrough'];
      const off = hash(t.q) % hosts.length;
      const slug = encodeURIComponent(t.q.trim().toLowerCase().replace(/\s+/g, '-'));
      n.innerHTML = `${top}<div class="pg-main"><h1>${esc(t.q)}</h1>${words.map((wd, i) => {
        const h = hosts[(off + i) % hosts.length];
        return `<a class="hit" data-open="${esc(h)}/${slug}"><span>${esc(h)}</span><b>${esc(cap(t.q))}: ${wd}</b>${lines(2, 50, 95)}</a>`;
      }).join('')}</div>`;
    }
    return n;
  }

  function renderFoot() {
    const list = $('#wsList');
    list.replaceChildren();
    S.spaces.forEach((w, i) => {
      const b = el('button', i === S.ws && !S.priv ? 'on' : '');
      b.type = 'button';
      b.innerHTML = `${lu(w.icon || 'layers')}<span>${esc(w.name)}</span>`;
      b.title = `${w.name}   Alt ${i + 1}`;
      b.addEventListener('click', () => switchWs(i));
      b.addEventListener('dblclick', () => openWsEdit(i, b));
      b.addEventListener('contextmenu', e => {
        e.preventDefault();
        wsMenu(i, e.clientX, e.clientY + 8);
      });
      list.append(b);
    });
    const add = el('button');
    add.type = 'button';
    add.setAttribute('aria-label', 'New workspace');
    add.innerHTML = ICON.plus;
    add.dataset.newws = '';
    add.title = 'New workspace';
    add.addEventListener('click', () => openWsEdit(-1, add));
    list.append(add);
    renderSideSpaces();
    document.querySelectorAll('.pg.settings').forEach(paintSpaces);
    syncUtil();
  }

  function cpuTick() {
    const w = sp();
    let total = 1 + Math.random() * 1.5;
    for (const x of allSpaces()) {
      for (const t of x.tabs) {
        if (t.asleep) {
          t.cpu = 0;
          continue;
        }
        const base = { video: 9, feed: 2.5, table: 1.5 }[t.kind] || 0.6;
        const seen = x === w && (t.id === w.a || t.id === w.b);
        t.cpu = base * (0.6 + Math.random() * 0.8) * (seen ? 1 : 0.45);
        total += t.cpu;
      }
    }
    S.cpuRaw = total;
    S.cpu = S.cfg.cpu_on ? Math.min(total, S.cfg.cpu_pct) : total;
    syncUtil();
    if (panelOpen === 'limits') paintHot();
  }

  function syncUtil() {
    const mb = memory();
    $('#ramText').textContent = `${(mb / 1024).toFixed(2)} GB`;
    $('#ramBar').style.setProperty('--p', clamp(mb / (S.cfg.ram_on ? S.cfg.ram_gb * 1024 : 4096), 0, 1));
    $('#cpuText').textContent = `${Math.round(S.cpu)}%`;
    $('#cpuBar').style.setProperty('--p', clamp(S.cpu / (S.cfg.cpu_on ? S.cfg.cpu_pct : 100), 0, 1));
    $('#util').title = `Memory ${(mb / 1024).toFixed(2)} GB, processor ${Math.round(S.cpu)}%. Click for limits   ${keyHint('limits')}`;
    $('#ramU').classList.toggle('lock', S.cfg.ram_on);
    $('#cpuU').classList.toggle('lock', S.cfg.cpu_on);
    if (lay > 1 && $('#ramBar2')) {
      $('#ramBar2').style.setProperty('--p', clamp(mb / (S.cfg.ram_on ? S.cfg.ram_gb * 1024 : 4096), 0, 1));
      $('#cpuBar2').style.setProperty('--p', clamp(S.cpu / (S.cfg.cpu_on ? S.cfg.cpu_pct : 100), 0, 1));
      $('#ramText2').textContent = `${(mb / 1024).toFixed(2)} GB`;
    }
    document.querySelectorAll('.limits').forEach(n => syncLimits(n));
  }

  function limitsHTML() {
    const tog = (key, label, small) => `<button type="button" class="tog${small ? ' small' : ''}" role="switch" data-tog="${key}" aria-label="${label}"></button>`;
    const block = (id, name, key, min, max, step) => `<div class="lim" data-lim="${id}">
<div class="lim-head"><span class="lim-name">${name}</span><b class="lim-val"></b>${tog(id + '_on', 'Limit ' + name.toLowerCase())}</div>
<div class="meter" data-meter="${key}" data-on="${id}_on" data-min="${min}" data-max="${max}" data-step="${step}"><i class="fill"></i><i class="notch"></i></div>
<div class="lim-foot"><span class="lim-note"></span><span class="hard">${tog(id + '_hard', 'Hard limit for ' + name.toLowerCase(), true)}Hard limit</span></div>
</div>`;
    return `<div class="limits">${block('ram', 'Memory', 'ram_gb', 0.5, 4, 0.1)}${block('cpu', 'Processor', 'cpu_pct', 5, 100, 1)}<div class="lim" data-lim="net">
<div class="lim-head"><span class="lim-name">Network</span><b class="lim-val"></b>${tog('net_on', 'Limit network')}</div>
<div class="lim-foot"><span class="lim-note"></span><select data-key="net_speed" aria-label="Network speed limit">${CHOICES.net_speed.map(([l, v]) => `<option value="${v}">${l}</option>`).join('')}</select></div>
</div></div>`;
  }

  function syncLimits(n) {
    const c = S.cfg;
    const mb = memory();
    const set = (id, on, val, p, lim, note) => {
      const box = $(`[data-lim="${id}"]`, n);
      if (!box) return;
      box.classList.toggle('on', on);
      $('.lim-val', box).textContent = val;
      $('.lim-note', box).textContent = note;
      const meter = $('.meter', box);
      if (meter) {
        meter.style.setProperty('--p', clamp(p, 0, 1));
        meter.style.setProperty('--lim', clamp(lim, 0, 1));
      }
    };
    set('ram', c.ram_on, `${(mb / 1024).toFixed(2)} GB`, mb / 4096, c.ram_gb / 4, c.ram_on ? `Tabs go to sleep above ${c.ram_gb} GB` : 'No limit. Drag the bar to set one.');
    const held = c.cpu_on && S.cpuRaw > c.cpu_pct;
    set('cpu', c.cpu_on, `${Math.round(S.cpu)}%`, S.cpu / 100, c.cpu_pct / 100, c.cpu_on ? (held ? `Holding back ${Math.round(S.cpuRaw - c.cpu_pct)}% to stay at ${c.cpu_pct}%` : `Held under ${c.cpu_pct}%`) : 'No limit. Drag the bar to set one.');
    const speed = (CHOICES.net_speed.find(x => x[1] === c.net_speed) || CHOICES.net_speed[3])[0];
    set('net', c.net_on, c.net_on ? speed : 'Full speed', 0, 0, c.net_on ? 'Pages load no faster than this' : 'No limit');
    n.querySelectorAll('[data-tog]').forEach(b => b.setAttribute('aria-checked', !!c[b.dataset.tog]));
    n.querySelectorAll('select[data-key]').forEach(s => {
      if (document.activeElement !== s) s.value = c[s.dataset.key];
    });
  }

  function wireControls(root) {
    const read = v => (v !== '' && !isNaN(v) ? Number(v) : v);
    root.addEventListener('click', e => {
      const tg = e.target.closest('[data-tog]');
      const pk = e.target.closest('.seg button, .pic');
      if (tg) setCfg({ [tg.dataset.tog]: !S.cfg[tg.dataset.tog] });
      else if (pk) setCfg({ [pk.parentNode.dataset.key]: read(pk.dataset.val) });
    });
    root.addEventListener('input', e => {
      const t = e.target;
      if (t.dataset.key) setCfg({ [t.dataset.key]: read(t.value) });
    });
    root.addEventListener('pointerdown', e => {
      const mt = e.target.closest('.meter');
      if (!mt) return;
      e.preventDefault();
      const min = Number(mt.dataset.min);
      const max = Number(mt.dataset.max);
      const step = Number(mt.dataset.step);
      const set = ev => {
        const r = mt.getBoundingClientRect();
        const v = clamp(((ev.clientX - r.left) / r.width) * max, min, max);
        setCfg({ [mt.dataset.meter]: Number((Math.round(v / step) * step).toFixed(2)), [mt.dataset.on]: true });
      };
      set(e);
      const up = () => {
        removeEventListener('pointermove', set);
        removeEventListener('pointerup', up);
      };
      addEventListener('pointermove', set);
      addEventListener('pointerup', up);
    });
  }

  let panelOpen = null;

  function paintExts() {
    $('#extList').innerHTML = S.exts
      .map((x, i) => `<div class="ext-row"><span class="fav" style="--fh:${x.hue}">${esc(x.name[0])}</span><span class="hot-t">${esc(x.name)}</span><button type="button" class="tog small" role="switch" data-ext="${i}" aria-checked="${x.on}" aria-label="Turn ${esc(x.name)} on or off"></button></div>`)
      .join('');
    $('#extCount').textContent = `${S.exts.filter(x => x.on).length} of ${S.exts.length} on`;
  }

  function paintHot() {
    const rows = allSpaces()
      .flatMap(x => x.tabs)
      .filter(t => !t.asleep && t.url)
      .sort((a, b) => (KIND_MB[b.kind] || 120) - (KIND_MB[a.kind] || 120))
      .slice(0, 4);
    $('#hot').innerHTML = rows.length
      ? rows.map(t => `<div class="hot-row" style="--w:${Math.min(1, (KIND_MB[t.kind] || 120) / 320)}">${favHTML(t)}<span class="hot-t">${esc(t.title)}</span><span class="hot-n">${KIND_MB[t.kind] || 120} MB</span><span class="hot-n">${Math.round(t.cpu || 0)}%</span><button type="button" data-sleep="${t.id}">Sleep</button></div>`).join('')
      : '<p class="hot-none">Every tab is asleep.</p>';
  }

  function togglePanel(which) {
    if (panelOpen === which) return closePanel();
    closePanel();
    panelOpen = which;
    const p = $(which === 'ext' ? '#extPanel' : '#panel');
    p.inert = false;
    p.classList.add('open');
    $(which === 'ext' ? '#extBtn' : '#util').setAttribute('aria-expanded', 'true');
    if (which === 'ext') {
      paintExts();
    } else {
      paintHot();
      syncUtil();
    }
  }

  function closePanel() {
    if (!panelOpen) return;
    const ext = panelOpen === 'ext';
    panelOpen = null;
    const p = $(ext ? '#extPanel' : '#panel');
    p.classList.remove('open');
    p.inert = true;
    $(ext ? '#extBtn' : '#util').setAttribute('aria-expanded', 'false');
  }

  function render() {
    const w = sp();
    const th = theme();
    T.hue = hueOf(w);
    T.fs = th.fog[0];
    T.fl = th.fog[1];
    T.ds = th.deep[0];
    T.dl = th.deep[1];
    root.style.setProperty('--hue', ((T.hue % 360) + 360) % 360);
    renderRail();
    renderPanes();
    renderFoot();
    syncShore();
    const t = active();
    document.title = t && t.url ? `${t.title} - Nisli` : 'Nisli';
    if (window.NisliDev) window.NisliDev.sync();
  }

  const bar = { open: false, items: [], sel: 0 };

  function fuzzy(needle, hay) {
    if (!needle) return { score: 0, at: [] };
    const a = needle.toLowerCase();
    const b = hay.toLowerCase();
    const at = [];
    let i = 0;
    let score = 0;
    let prev = -2;
    for (let j = 0; j < b.length && i < a.length; j++) {
      if (b[j] !== a[i]) continue;
      score += (j === prev + 1 ? 6 : 1) + (j === 0 || /[\s/.\-_:]/.test(b[j - 1]) ? 5 : 0);
      at.push(j);
      prev = j;
      i++;
    }
    return i === a.length ? { score: score - at[0] * 0.1 - b.length * 0.01, at } : null;
  }

  const isUrl = s => /^(https?:\/\/)?(localhost|[\w-]+(\.[\w-]+)+)(:\d+)?([/?#]\S*)?$/i.test(s) || /^nisli:\/\/\w+$/.test(s);

  function commands() {
    const w = sp();
    const t = active();
    const host = t && t.host && t.host !== 'nisli' ? t.host : '';
    return [
      ['New tab', keyHint('newtab'), newTab],
      ['Close tab', keyHint('close'), () => t && closeTab(t.id)],
      [w.b ? 'Close split view' : 'Split view', keyHint('split'), toggleSplit],
      w.b && ['Focus the other pane', keyHint('other'), focusOther],
      [S.pinned ? 'Hide tabs until hover' : 'Keep tabs visible', keyHint('tabsvis'), toggleRail],
      !lay && [topTabs() ? 'Move tabs to the left' : 'Move tabs to the top', '', () => setCfg({ tabs_side: topTabs() ? 'left' : 'top' })],
      ...(lay > 1 ? Object.keys(RAILS).filter(k => k !== S.cfg.rail_side).map(k => [`Move the rail: ${RAILS[k]}`, '', () => moveRail(k)]) : []),
      t && t.url && [t.pinned ? 'Unpin tab' : 'Pin tab', keyHint('pin'), () => togglePin(t.id)],
      ['Reload page', keyHint('reload'), reload],
      ['Reopen closed tab', keyHint('reopen'), reopen],
      ['Sleep other tabs', keyHint('sleep'), sleepOthers],
      host && [`Turn adblock ${t.adblock ? 'off' : 'on'} for ${host}`, '', toggleAdblock],
      ['Fill password', keyHint('fill'), fillPassword],
      [S.priv ? 'Close private window' : 'Open private window', keyHint('private'), togglePrivate],
      ...S.spaces.map((x, i) => (i !== S.ws || S.priv) && [`Switch to ${x.name}`, keyHint('ws') ? keyHint('ws').replace('1 to 9', String(i + 1)) : '', () => switchWs(i)]),
      ['New workspace', '', () => openWsEdit()],
      ['Manage workspaces', '', () => openSettings('spaces')],
      ['Open the limits panel', keyHint('limits'), () => togglePanel('limits')],
      ['Open extensions', keyHint('exts'), () => togglePanel('ext')],
      ['Open settings', keyHint('settings'), () => openSettings()],
      ['Change shortcuts', '', () => openSettings('keys')],
      ...(window.NisliDev ? window.NisliDev.commands() : []),
      ...THEMES.filter(x => x.id !== S.cfg.theme).map(x => [`Theme: ${x.name}`, '', () => setCfg({ theme: x.id, accent: x.accent })]),
    ].filter(Boolean);
  }

  function buildItems(text) {
    const w = sp();
    const raw = text.trim();
    const only = raw.startsWith('>');
    const needle = only ? raw.slice(1).trim() : raw;
    const out = [];
    const named = raw.match(/^workspace\s+(.+)$/i);
    if (named) return [{ sec: 'Workspace', label: `Create workspace "${named[1].trim()}"`, icon: ICON.space, kbd: 'Enter', run: () => newWs(named[1].trim()) }];
    if (needle && !only) {
      const pm = needle.match(/^(\S+)\s+(.+)$/);
      const host = pm && (S.cfg.prefixes.find(p => p[0] && p[1] && p[0].toLowerCase() === pm[1].toLowerCase()) || [])[1];
      const searchItem = (h, text) => ({
        sec: 'Go',
        label: `Search ${siteName(h)} for "${text}"`,
        icon: ICON.search,
        kbd: 'Enter',
        run: mode => go({ url: `${h}/search?q=${encodeURIComponent(text)}`, kind: 'search', q: text, engine: siteName(h) }, mode),
      });
      if (host) {
        out.push(searchItem(host, pm[2]));
      } else {
        if (isUrl(needle)) out.push({ sec: 'Go', label: `Open ${needle.replace(/^https?:\/\//, '')}`, icon: ICON.go, kbd: 'Enter', run: mode => go(needle, mode) });
        out.push(searchItem(S.cfg.search, needle));
      }
    }
    if (!only) {
      const rows = [];
      for (const x of S.priv ? [S.priv] : S.spaces) {
        if (!needle && x !== w) continue;
        for (const t of x.tabs) {
          if (!t.url || (!needle && t === active())) continue;
          const m = fuzzy(needle, t.title) || (needle && fuzzy(needle, t.url) ? { score: 1, at: [] } : null);
          if (!m) continue;
          rows.push({ sec: x === w ? 'Tabs' : x.name, label: t.title, at: m.at, tab: t, sub: t.asleep ? 'asleep' : '', rank: (x === w ? 1000 : 0) + m.score, run: () => jump(x, t) });
        }
      }
      rows.sort((p, c) => (needle ? c.rank - p.rank : c.tab.last - p.tab.last));
      const kept = rows.slice(0, 7);
      kept.sort((p, c) => (p.sec === 'Tabs' ? 0 : 1) - (c.sec === 'Tabs' ? 0 : 1) || (p.sec < c.sec ? -1 : p.sec > c.sec ? 1 : 0));
      out.push(...kept);
      if (needle && !S.priv) {
        const past = [];
        for (const h of S.history) {
          const m = fuzzy(needle, h.title);
          if (m) past.push({ sec: 'History', label: h.title, at: m.at, icon: ICON.clock, rank: m.score, run: mode => go(h.spec, mode) });
        }
        past.sort((p, c) => c.rank - p.rank);
        out.push(...past.slice(0, 4));
      }
    }
    const cmds = [];
    for (const [label, kbd, fn] of commands()) {
      const m = fuzzy(needle, label);
      if (m) cmds.push({ sec: 'Commands', label, at: m.at, icon: ICON.cmd, kbd, rank: m.score, run: fn });
    }
    if (needle) cmds.sort((p, c) => c.rank - p.rank);
    out.push(...cmds.slice(0, needle ? 7 : 8));
    return out;
  }

  function jump(x, t) {
    if (x === sp()) return show(t.id);
    const i = S.spaces.indexOf(x);
    if (i < 0) return;
    x.a = t.id;
    x.b = null;
    x.focus = 'a';
    switchWs(i);
  }

  function mark(label, at) {
    if (!at || !at.length) return esc(label);
    const hit = new Set(at);
    let html = '';
    for (let i = 0; i < label.length; i++) html += hit.has(i) ? `<mark>${esc(label[i])}</mark>` : esc(label[i]);
    return html;
  }

  function renderResults() {
    bar.items = buildItems(q.value);
    bar.sel = clamp(bar.sel, 0, Math.max(0, bar.items.length - 1));
    results.replaceChildren();
    let sec = null;
    let i = 0;
    if (topTabs() && marksMode === 'd' && !q.value.trim()) {
      const box = el('div', 'bar-marks');
      box.innerHTML = '<div class="sec" style="--i:0">Bookmarks</div>' + groupsHTML();
      box.addEventListener('click', e => {
        const b = e.target.closest('[data-open]');
        if (!b) return;
        closeBar();
        go(b.dataset.open, e.ctrlKey || e.shiftKey ? 'tab' : 'here');
      });
      results.append(box);
      i = 4;
    }
    bar.items.forEach((it, idx) => {
      if (it.sec !== sec) {
        sec = it.sec;
        const s = el('div', 'sec', sec);
        s.style.setProperty('--i', i++);
        results.append(s);
      }
      const n = el('div', 'res' + (idx === bar.sel ? ' sel' : ''));
      n.setAttribute('role', 'option');
      n.style.setProperty('--i', i++);
      if (it.tab) {
        const f = el('span', 'fav');
        f.innerHTML = favInner(it.tab.host, it.tab.letter);
        f.classList.toggle('real', REAL.has(it.tab.host));
        f.style.setProperty('--fh', it.tab.hue);
        n.append(f);
      } else {
        const g = el('span', 'glyph');
        g.innerHTML = it.icon;
        n.append(g);
      }
      const l = el('span', 'lbl');
      l.innerHTML = mark(it.label, it.at);
      n.append(l);
      if (it.sub) n.append(el('span', 'sub', it.sub));
      if (it.kbd) n.append(el('kbd', null, it.kbd));
      n.addEventListener('pointermove', () => select(idx));
      n.addEventListener('click', e => runItem(idx, e));
      results.append(n);
    });
  }

  function select(idx) {
    if (!bar.items.length) return;
    bar.sel = (idx + bar.items.length) % bar.items.length;
    const rows = results.querySelectorAll('.res');
    rows.forEach((n, i) => n.classList.toggle('sel', i === bar.sel));
    if (rows[bar.sel]) rows[bar.sel].scrollIntoView({ block: 'nearest' });
  }

  function runItem(idx, e) {
    const it = bar.items[idx];
    if (!it) return;
    const mode = e.altKey ? 'split' : e.shiftKey ? 'tab' : 'here';
    closeBar();
    it.run(mode);
  }

  function openBar(prefill = '') {
    bar.open = true;
    barEl.inert = false;
    peek(false);
    body.classList.add('bar-open');
    q.value = prefill;
    bar.sel = 0;
    results.classList.add('fresh');
    renderResults();
    q.focus();
    const r = barEl.getBoundingClientRect();
    T.bar[0] = 0.5;
    T.bar[1] = (innerHeight * 0.17 + 30) / innerHeight;
    T.bar[2] = 1;
    if (r.width && !F.bar[2]) {
      F.bar[0] = T.bar[0];
      F.bar[1] = T.bar[1];
    }
    if (!S.barUsed) {
      S.barUsed = true;
      hint.classList.add('used');
    }
  }

  function closeBar() {
    if (!bar.open) return;
    bar.open = false;
    body.classList.remove('bar-open');
    barEl.inert = true;
    T.bar[2] = 0;
    q.blur();
  }

  const vault = { open: false, pin: '', then: null, timer: 0 };
  const locked = () => now() < S.lockUntil;

  function fillPassword() {
    const t = active();
    if (!t || t.kind !== 'login') return toast('Open the Sign in tab to try the vault');
    const pane = panes[sp().focus === 'b' && sp().b ? 'b' : 'a'];
    openVault(t.host, () => {
      const u = $('.u', pane);
      const p = $('.p', pane);
      if (!u || !p) return;
      u.value = 'mistwalker';
      p.value = 'correct-horse-battery';
      u.classList.add('filled');
      p.classList.add('filled');
      toast('Filled from the vault');
    });
  }

  function openVault(host, then) {
    vault.open = true;
    vault.pin = '';
    vault.then = then;
    vaultEl.inert = false;
    vaultEl.classList.add('open');
    body.classList.add('sheet-open');
    T.bar[0] = 0.5;
    T.bar[1] = 0.5;
    T.bar[2] = 0.8;
    $('#vaultFor').textContent = `Enter your PIN to fill ${host}`;
    paintVault();
    clearInterval(vault.timer);
    vault.timer = setInterval(() => vault.open && paintVault(), 500);
  }

  function closeVault() {
    vault.open = false;
    clearInterval(vault.timer);
    vaultEl.classList.remove('open', 'wrong');
    vaultEl.inert = true;
    body.classList.remove('sheet-open');
    T.bar[2] = 0;
  }

  function paintVault(note) {
    const dots = $('#dots');
    const count = Math.max(4, vault.pin.length);
    if (dots.children.length !== count) dots.replaceChildren(...Array.from({ length: count }, () => el('i')));
    [...dots.children].forEach((d, i) => d.classList.toggle('on', i < vault.pin.length));
    const msg = $('#vaultMsg');
    if (locked()) {
      const s = Math.ceil((S.lockUntil - now()) / 1000);
      msg.textContent = `Too many wrong tries. Locked for ${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`;
    } else if (note) {
      msg.textContent = note;
    } else if (!S.tries) {
      msg.textContent = `The PIN in this preview is ${PIN}`;
    }
  }

  function wrongPin() {
    S.tries++;
    vault.pin = '';
    vaultEl.classList.remove('wrong');
    void vaultEl.offsetWidth;
    vaultEl.classList.add('wrong');
    if (S.tries >= 5) {
      S.lockUntil = now() + 60000 * 2 ** S.locks++;
      S.tries = 0;
      paintVault();
    } else {
      paintVault(`Wrong PIN. ${5 - S.tries} ${5 - S.tries === 1 ? 'try' : 'tries'} left`);
    }
  }

  function vaultKey(e) {
    if (e.key === 'Escape') return closeVault();
    if (locked()) return;
    if (/^\d$/.test(e.key)) {
      if (vault.pin.length < 6) vault.pin += e.key;
      if (vault.pin === PIN) {
        S.tries = 0;
        paintVault();
        F.ring = [0.5, 0.5, 0.02, 1];
        const then = vault.then;
        setTimeout(() => {
          closeVault();
          if (then) then();
        }, 200);
        return;
      }
      if (vault.pin.length === 6) return wrongPin();
      paintVault();
    } else if (e.key === 'Backspace') {
      vault.pin = vault.pin.slice(0, -1);
      paintVault();
    } else if (e.key === 'Enter' && vault.pin.length >= 4) {
      wrongPin();
    }
  }

  function save() {
    try {
      localStorage.setItem('nisli-preview', JSON.stringify(S.cfg));
    } catch (e) {}
  }

  function load() {
    if (shot) return;
    try {
      const saved = JSON.parse(localStorage.getItem('nisli-preview'));
      if (!saved) return;
      for (const k of Object.keys(DEFAULTS)) {
        if (typeof saved[k] === typeof DEFAULTS[k] && Array.isArray(saved[k]) === Array.isArray(DEFAULTS[k])) S.cfg[k] = saved[k];
      }
    } catch (e) {}
  }

  const accentNow = () => (S.preview ? theme().accent : S.cfg.accent);

  function apply() {
    root.style.setProperty('--accent', accentNow());
    root.style.setProperty('--sat', theme().sat);
    root.style.setProperty('--mist', S.cfg.mist);
    root.style.setProperty('--m', M());
    root.style.setProperty('--rail', S.cfg.tabs_width + 'px');
    S.pinned = !!lay || S.cfg.tabs === 'pinned';
    if (S.pinned) S.peek = false;
    syncRail();
    budget();
    render();
    syncSide();
    document.querySelectorAll('.set').forEach(set => syncSettings(set));
  }

  function setCfg(patch) {
    const side = S.cfg.tabs_side;
    Object.assign(S.cfg, patch);
    save();
    apply();
    if (S.cfg.tabs_side !== side) {
      closePanel();
      railEl.animate([{ opacity: 0, filter: 'blur(12px)' }, { opacity: 1, filter: 'blur(0px)' }], { duration: 460 * M(), easing: OUT });
    }
  }

  const tint = (h, [s, l]) => `hsl(${h} ${Math.round(s * 100)}% ${Math.round(l * 100)}%)`;
  const SECTIONS = [['look', 'Look'], ['tabs', lay > 1 ? 'Layout' : 'Tabs'], ['spaces', 'Spaces'], ['limits', 'Limits'], ['keys', 'Keys'], ['search', 'Search'], ['vault', 'Vault'], ['marks', 'Bookmarks'], ['data', 'Data']];

  function paintMarks(n) {
    const box = $('.bm-list', n);
    if (!box) return;
    const last = MARKS.length - 1;
    box.innerHTML = MARKS.map((m, i) => {
      const folder = typeof m !== 'string';
      const d = folder ? null : describe(m);
      const name = folder ? m[0] : siteName(d.host);
      return `<div class="bm">${folder ? `<span class="fav none">${ICON.folder}</span>` : favHTML(d)}<div class="sp-t"><b>${esc(name)}</b><small>${folder ? `${m[1].length} inside` : esc(d.host)}</small></div><span class="sp-acts"><button type="button" data-bmmove="${i}" data-d="-1" title="Move up" aria-label="Move ${esc(name)} up"${i ? '' : ' disabled'}>${lu('arrow-up')}</button><button type="button" data-bmmove="${i}" data-d="1" title="Move down" aria-label="Move ${esc(name)} down"${i < last ? '' : ' disabled'}>${lu('arrow-down')}</button><button type="button" class="del" data-bmdel="${i}" title="Remove" aria-label="Remove ${esc(name)}">${lu('trash-2')}</button></span></div>`;
    }).join('');
  }

  function paintSpaces(n) {
    const box = $('.sp-list', n);
    if (!box) return;
    const last = S.spaces.length - 1;
    box.innerHTML = S.spaces
      .map((w, i) => {
        const asleep = w.tabs.filter(t => t.asleep).length;
        const here = i === S.ws && !S.priv;
        return `<div class="sp${here ? ' on' : ''}">${wsChip(w)}<div class="sp-t"><b>${esc(w.name)}</b><small>${w.tabs.length} ${w.tabs.length === 1 ? 'tab' : 'tabs'}${asleep ? `, ${asleep} asleep` : ''}${here ? ', open now' : ''}</small></div><span class="sp-acts"><button type="button" data-spedit="${i}" title="Edit name and icon" aria-label="Edit ${esc(w.name)}">${lu('pencil')}</button><button type="button" data-spmove="${i}" data-d="-1" title="Move up" aria-label="Move ${esc(w.name)} up"${i ? '' : ' disabled'}>${lu('arrow-up')}</button><button type="button" data-spmove="${i}" data-d="1" title="Move down" aria-label="Move ${esc(w.name)} down"${i < last ? '' : ' disabled'}>${lu('arrow-down')}</button><button type="button" class="del" data-spdel="${i}" title="Delete" aria-label="Delete ${esc(w.name)}"${last ? '' : ' disabled'}>${lu('trash-2')}</button></span></div>`;
      })
      .join('');
  }

  function openSettings(sec) {
    if (sec) S.setSec = sec;
    openInternal('nisli://settings', 'tab');
    if (sec) document.querySelectorAll('.pg.settings').forEach(n => showSection(n, sec));
  }

  function sectionHTML(id) {
    const seg = key => `<div class="seg" data-key="${key}" style="--n:${CHOICES[key].length}">${CHOICES[key].map(([l, v]) => `<button type="button" data-val="${v}">${l}</button>`).join('')}</div>`;
    const lab = (label, hint, forId) => `<${forId ? `label for="${forId}"` : 'div'} class="lab"><b>${label}</b>${hint ? `<small>${hint}</small>` : ''}</${forId ? 'label' : 'div'}>`;
    const row = (label, hint, control) => `<div class="field">${lab(label, hint)}${control}</div>`;
    const sel = (key, label, hint) => `<div class="field">${lab(label, hint, 'set-' + key)}<select id="set-${key}" data-key="${key}">${CHOICES[key].map(([l, v]) => `<option value="${v}">${l}</option>`).join('')}</select></div>`;
    const slide = (key, label, hint, min, max, step) => `<div class="field">${lab(label, hint, 'set-' + key)}<div class="slide"><input id="set-${key}" type="range" min="${min}" max="${max}" step="${step}" data-key="${key}"><output data-out="${key}"></output></div></div>`;
    const pic = (val, art, label) => `<button type="button" class="pic" data-val="${val}"><i class="${art}"></i><span>${label}</span></button>`;
    const ipic = (val, icon, label) => `<button type="button" class="pic" data-val="${val}"><i class="mock m-${val}"><b></b><b></b><b></b><u></u><em></em><s></s></i><span>${label}</span></button>`;
    const flip = (key, label, hint) => row(label, hint, `<button type="button" class="tog" role="switch" data-tog="${key}" aria-label="${label}"></button>`);
    const pill = (icon, label, say) => `<button type="button" class="add" data-say="${esc(say)}">${lu(icon)}${label}</button>`;
    const card = (title, note, inner) => `<section class="card"><header><h3>${title}</h3>${note ? `<p>${note}</p>` : ''}</header>${inner}</section>`;
    const sleep = card('Sleep', 'Sleeping tabs give their memory back and wake when you click them.', sel('sleep_after_minutes', 'Put a tab to sleep after') + sel('sleep_workspace_minutes', 'Put a workspace to sleep after'));
    if (id === 'look') {
      return (
        card('Theme', 'A fog colour and the light that goes with it.', `<div class="vials">${THEMES.map(t => `<button type="button" class="vial" data-theme="${t.id}" style="--a:${tint(t.hue, t.deep)};--b:${tint(t.hue, t.fog)};--c:${t.accent}"><i></i><span>${t.name}</span></button>`).join('')}</div>`) +
        card(
          'Colour and mist',
          '',
          row('Accent', 'The light on the active tab, switches and sliders', `<div class="swatches">${ACCENTS.map(c => `<button type="button" class="sw" data-accent="${c}" style="--c:${c}" aria-label="Accent ${c}"></button>`).join('')}<input type="color" data-key="accent" aria-label="Custom accent colour"></div>`) + slide('mist', 'Mist', 'How much fog there is', 0, 1.5, 0.05),
        ) +
        card('Motion', '', row('Animations', 'Calm is slower, Quick is snappier', seg('motion')) + row('Workspace switch', 'What you see when you move to another workspace', seg('ws_switch'))) +
        card('Sites', '', flip('shield', 'Block ads and trackers', 'Stops them before they load') + flip('notify', 'Site notifications', 'A site asks once, then can notify you while Nisli is open') + flip('xray_grade', 'Show the X-ray grade', 'A security grade for every site, next to the lock'))
      );
    }
    if (id === 'tabs') {
      if (lay > 1) {
        return (
          card('Rail', 'Where workspaces, bookmarks and tools sit.', `<div class="pics" data-key="rail_side">${ipic('right', 'panel-right', 'On the right')}${ipic('left', 'panel-left', 'On the left')}${ipic('row', 'panel-top', 'Third row')}</div>`) +
          card(
            'New tab page',
            'Right-click a tile there to move or hide it. Tiles follow the order of your bookmarks.',
            flip('home_tiles', 'Shortcut tiles', 'Your first bookmarks as big icons') + row('How many tiles', '', seg('home_count')) + flip('home_stats', 'Stats line', 'Sleeping tabs, memory given back and trackers stopped'),
          ) +
          sleep
        );
      }
      return (
        card(
          'Tabs',
          '',
          `<div class="pics" data-key="tabs_side">${pic('top', 'd-top', 'On top')}${pic('left', 'd-left', 'On the left')}</div><div class="pics" data-key="tabs">${pic('pinned', 'd-show', 'Always visible')}${pic('peek', 'd-hide', 'Hidden until you reach for them')}</div>${slide('tabs_width', 'Width of the left list', '', 200, 360, 4)}`,
        ) + sleep
      );
    }
    if (id === 'spaces') {
      return card('Workspaces', 'Each one keeps its own tabs and tints the fog. Right-click a workspace anywhere for the same options.', `<div class="sp-list"></div><button type="button" class="add" data-spnew>${lu('plus')}New workspace</button>`);
    }
    if (id === 'limits') {
      return `<p class="lede">Drag a bar to set a ceiling. The lock in the corner shows when one is on.</p>${limitsHTML()}`;
    }
    if (id === 'keys') {
      return (
        card('Shortcuts', 'Click a shortcut, then press the new keys. Backspace clears it and Esc cancels. The switch turns one off without losing it.', `<div class="keys"></div>`) +
        `<button type="button" class="add" data-reset-keys>${lu('rotate-cw')}Reset every shortcut</button><p class="note">This preview runs inside another browser, which keeps a few combinations such as Ctrl T and Ctrl W for itself. Nisli will not have that limit.</p>`
      );
    }
    if (id === 'vault') {
      return (
        card(
          'Vault',
          'Passwords are locked with your PIN and never leave this computer.',
          row('PIN', 'Not set yet. Pick one now or when you save your first password', pill('key-round', 'Set a PIN', 'The PIN pad opens here in the real browser')) + flip('offer_pass', 'Offer to save passwords', 'A prompt shows up after you type one into a sign-in page'),
        ) + card('Saved passwords', 'Ctrl Shift L fills the one for the page you are on. Alt Shift L saves by hand.', `<div class="field"><div class="lab"><b>Nothing saved yet.</b><small>Sign in somewhere and Nisli offers to keep the password. Data imports the ones you already have.</small></div></div>`)
      );
    }
    if (id === 'marks') {
      return card('Bookmarks', 'They sit in the rail and become the tiles on the new tab page. The order here is the order everywhere.', `<div class="bm-list"></div>`);
    }
    if (id === 'data') {
      const none = 'The preview has no files. The real browser opens a file picker here';
      return (
        card('Bookmarks', `${MARKS.length} saved. Importing only adds what is missing.`, `<div class="pills">${pill('download', 'From Chrome', none)}${pill('download', 'From Edge', none)}${pill('download', 'From a file', none)}${pill('upload', 'Export', none)}</div><p class="fine">Export writes one HTML file that every browser can read.</p>`) +
        card('Passwords', '0 in the vault. Both ways ask for your PIN.', `<div class="pills">${pill('download', 'Import a CSV', none)}${pill('upload', 'Export a CSV', none)}</div><p class="fine">Other browsers keep passwords locked. Export a CSV there, then import it here.<br>An exported CSV is plain text. Delete it once you are done.</p>`) +
        card('Extensions', 'The list holds names and store links, not the extensions themselves.', `<div class="pills">${pill('download', 'From Chrome', none)}${pill('download', 'From a list', none)}${pill('upload', 'Export the list', none)}</div><p class="fine">Each one has to be added by hand, so importing opens the store pages as sleeping tabs.</p>`)
      );
    }
    const engines = CHOICES.search.map(([name, host]) => `<button type="button" class="pic eng" data-val="${host}">${favHTML(describe(host))}<span>${name}</span></button>`).join('');
    return card('Search engine', 'Used when you type words instead of an address.', `<div class="pics engs" data-key="search">${engines}</div>`) + card('Site shortcuts', 'Type one before your words to search that site directly, like gh tokio.', `<div class="pfxs"></div><button type="button" class="add" data-add-pfx>${lu('plus')}Add a shortcut</button>`);
  }

  function showSection(n, id, instant) {
    S.setSec = id;
    n.querySelectorAll('[data-sec]').forEach(b => b.classList.toggle('on', b.dataset.sec === id));
    const box = $('.set-body', n);
    box.innerHTML = sectionHTML(id);
    if (id === 'search') paintShortcuts(n);
    if (id === 'keys') paintKeys(n);
    if (id === 'spaces') paintSpaces(n);
    if (id === 'marks') paintMarks(n);
    syncSettings($('.set', n));
    if (!instant) {
      box.animate([{ opacity: 0, filter: 'blur(10px)', transform: 'translateY(16px)' }, { opacity: 1, filter: 'blur(0px)', transform: 'translateY(0)' }], { duration: 420 * M(), easing: OUT });
    }
  }

  function buildSettings(n) {
    n.innerHTML = `<div class="set"><nav class="set-nav" aria-label="Settings sections"><div class="set-brand">${ownIcon('set')}<span>Settings</span></div>${SECTIONS.map(([id, name], i) => `<button type="button" data-sec="${id}" style="--i:${i}">${name}</button>`).join('')}<p>Saved to nisli.toml as you go.</p></nav><div class="set-body"></div></div>`;
    wireControls(n);
    n.addEventListener('click', e => {
      const hit = s => e.target.closest(s);
      const sec = hit('[data-sec]');
      const th = hit('[data-theme]');
      const ac = hit('[data-accent]');
      const rm = hit('[data-rm]');
      const rb = hit('[data-rebind]');
      const kt = hit('[data-keytog]');
      const se = hit('[data-spedit]');
      const sm = hit('[data-spmove]');
      const sd = hit('[data-spdel]');
      const sn = hit('[data-spnew]');
      const say = hit('[data-say]');
      const bm = hit('[data-bmmove]');
      const bd = hit('[data-bmdel]');
      if (say) return toast(say.dataset.say);
      if (bm || bd) {
        const i = Number((bm || bd).dataset.bmmove ?? bd.dataset.bmdel);
        if (bd) MARKS.splice(i, 1);
        else {
          const to = i + Number(bm.dataset.d);
          if (to >= 0 && to < MARKS.length) [MARKS[i], MARKS[to]] = [MARKS[to], MARKS[i]];
        }
        renderLayMarks();
        return paintMarks(n);
      }
      if (se) return openWsEdit(Number(se.dataset.spedit), se);
      if (sm) return moveWs(Number(sm.dataset.spmove), Number(sm.dataset.d));
      if (sd) return deleteWs(Number(sd.dataset.spdel));
      if (sn) return openWsEdit(-1, sn);
      if (sec) {
        if (sec.dataset.sec !== S.setSec) showSection(n, sec.dataset.sec);
      } else if (th) {
        S.preview = null;
        F.ring = [e.clientX / innerWidth, e.clientY / innerHeight, 0.02, 1];
        setCfg({ theme: th.dataset.theme, accent: (THEMES.find(x => x.id === th.dataset.theme) || THEMES[0]).accent });
      } else if (ac) {
        setCfg({ accent: ac.dataset.accent });
      } else if (rm) {
        S.cfg.prefixes.splice(Number(rm.dataset.rm), 1);
        save();
        paintShortcuts(n);
      } else if (hit('[data-add-pfx]')) {
        S.cfg.prefixes.push(['', '']);
        paintShortcuts(n);
        const fields = n.querySelectorAll('.pfx input');
        if (fields.length) fields[fields.length - 2].focus();
      } else if (rb) {
        rebind(n, rb);
      } else if (kt) {
        const id = kt.dataset.keytog;
        S.cfg.keys_off = keyOn(id) ? [...S.cfg.keys_off, id] : S.cfg.keys_off.filter(x => x !== id);
        save();
        paintKeys(n);
      } else if (hit('[data-reset-keys]')) {
        S.cfg.keys = {};
        S.cfg.keys_off = [];
        save();
        paintKeys(n);
        toast('Every shortcut is back to its default');
      }
    });
    n.addEventListener('input', e => {
      const t = e.target;
      if (!t.dataset.pfx) return;
      S.cfg.prefixes[Number(t.dataset.pfx)][Number(t.dataset.col)] = t.value.trim();
      save();
    });
    n.addEventListener('pointerover', e => {
      const v = e.target.closest('.vial');
      if (!v || S.preview === v.dataset.theme || v.dataset.theme === S.cfg.theme) return;
      S.preview = v.dataset.theme;
      root.style.setProperty('--accent', accentNow());
      root.style.setProperty('--sat', theme().sat);
      render();
    });
    n.addEventListener('pointerout', e => {
      if (!S.preview || !e.target.closest('.vial')) return;
      S.preview = null;
      root.style.setProperty('--accent', accentNow());
      root.style.setProperty('--sat', theme().sat);
      render();
    });
    showSection(n, S.setSec, true);
  }

  function paintShortcuts(n) {
    const box = $('.pfxs', n);
    if (!box) return;
    box.innerHTML = S.cfg.prefixes
      .map((p, i) => `<div class="pfx"><input data-pfx="${i}" data-col="0" value="${esc(p[0])}" aria-label="Shortcut" spellcheck="false"><input data-pfx="${i}" data-col="1" value="${esc(p[1])}" aria-label="Site it searches" spellcheck="false"><button type="button" data-rm="${i}" aria-label="Remove shortcut">${ICON.x}</button></div>`)
      .join('');
  }

  function paintKeys(n) {
    const box = $('.keys', n);
    if (!box) return;
    box.innerHTML = ACTIONS.map(([id, label]) => `<div class="key${keyOn(id) ? '' : ' off'}"><span>${label}</span><button type="button" class="chip" data-rebind="${id}">${esc(comboText(comboOf(id)))}</button><button type="button" class="tog small" role="switch" data-keytog="${id}" aria-checked="${keyOn(id)}" aria-label="Turn the ${label} shortcut on or off"></button></div>`).join('');
  }

  function rebind(n, chip) {
    const id = chip.dataset.rebind;
    if (capture) capture.done();
    chip.classList.add('wait');
    chip.textContent = id === 'ws' ? 'Press keys with a number' : 'Press keys';
    capture = {
      id,
      done: () => {
        capture = null;
        paintKeys(n);
      },
    };
  }

  function captureKey(e) {
    const { id, done } = capture;
    if (e.key === 'Escape') return done();
    if (e.key === 'Backspace' || e.key === 'Delete') {
      S.cfg.keys[id] = '';
      save();
      return done();
    }
    if (MOD_CODES.includes(e.code)) return;
    const mods = modsOf(e);
    const digit = /^Digit[1-9]$/.test(e.code);
    if (!mods || mods === 'Shift+') return toast('Hold Ctrl or Alt with the key');
    if (id === 'ws' && !digit) return toast('Press it together with a number');
    const combo = mods + (id === 'ws' ? 'Digit' : e.code);
    const clash = ACTIONS.find(a => a[0] !== id && comboOf(a[0]) === combo);
    if (clash) {
      S.cfg.keys[clash[0]] = '';
      toast(`${clash[1]} lost its shortcut`);
    }
    S.cfg.keys[id] = combo;
    save();
    done();
  }

  function syncSettings(set) {
    const c = S.cfg;
    set.querySelectorAll('[data-theme]').forEach(b => b.classList.toggle('on', b.dataset.theme === c.theme));
    set.querySelectorAll('[data-accent]').forEach(b => b.classList.toggle('on', b.dataset.accent.toLowerCase() === c.accent.toLowerCase()));
    set.querySelectorAll('[data-tog]').forEach(b => b.setAttribute('aria-checked', !!c[b.dataset.tog]));
    set.querySelectorAll('.seg, .pics').forEach(g => {
      let on = null;
      g.querySelectorAll('button').forEach(b => {
        const hit = b.dataset.val === String(c[g.dataset.key]);
        b.classList.toggle('on', hit);
        if (hit) on = b;
      });
      if (on && g.classList.contains('seg')) g.style.setProperty('--i', [...g.children].indexOf(on));
    });
    set.querySelectorAll('input[data-key], select[data-key]').forEach(i => {
      if (document.activeElement !== i || i.type === 'color') i.value = c[i.dataset.key];
      if (i.type === 'range') i.style.setProperty('--p', (c[i.dataset.key] - i.min) / (i.max - i.min));
    });
    set.querySelectorAll('output[data-out]').forEach(o => {
      const v = c[o.dataset.out];
      o.textContent = o.dataset.out === 'mist' ? `${Math.round(v * 100)}%` : `${v} px`;
    });
    set.querySelectorAll('.limits').forEach(n => syncLimits(n));
  }

  function toast(text) {
    const n = el('div', 'toast', text);
    $('#toasts').append(n);
    n.animate([{ opacity: 0, transform: 'translateY(12px)', filter: 'blur(8px)' }, { opacity: 1, transform: 'translateY(0)', filter: 'blur(0px)' }], { duration: 300 * M(), easing: OUT });
    setTimeout(() => {
      n.animate([{ opacity: 1, filter: 'blur(0px)' }, { opacity: 0, filter: 'blur(8px)' }], { duration: 200 * M(), easing: 'ease-in', fill: 'forwards' });
      setTimeout(() => n.remove(), 200 * M() + 20);
    }, 2600);
  }

  q.addEventListener('input', () => {
    results.classList.remove('fresh');
    bar.sel = 0;
    renderResults();
  });

  q.addEventListener('keydown', e => {
    if (e.key === 'ArrowDown' || (e.key === 'Tab' && !e.shiftKey)) {
      e.preventDefault();
      select(bar.sel + 1);
    } else if (e.key === 'ArrowUp' || (e.key === 'Tab' && e.shiftKey)) {
      e.preventDefault();
      select(bar.sel - 1);
    } else if (e.key === 'Enter') {
      e.preventDefault();
      runItem(bar.sel, e);
    } else if (e.key === 'Escape') {
      e.preventDefault();
      closeBar();
    }
  });

  const RUN = {
    bar: () => (bar.open ? closeBar() : openBar()),
    address: () => {
      const t = active();
      openBar(t && t.url ? t.url : '');
      q.select();
    },
    newtab: newTab,
    close: () => {
      const t = active();
      if (!t) return;
      if (t.pinned) return toast('Pinned tabs stay open. Unpin it first');
      closeTab(t.id);
    },
    reopen,
    next: () => step(1),
    prev: () => step(-1),
    split: toggleSplit,
    other: focusOther,
    narrow: () => resize(-0.06),
    widen: () => resize(0.06),
    tabsvis: toggleRail,
    pin: () => active() && togglePin(active().id),
    reload,
    sleep: sleepOthers,
    fill: fillPassword,
    private: togglePrivate,
    limits: () => togglePanel('limits'),
    exts: () => togglePanel('ext'),
    settings: () => openSettings(),
    marks: () => toggleMarks(),
    back: () => hop(-1),
    fwd: () => hop(1),
    devtools: () => window.NisliDev && window.NisliDev.toggle(),
    picker: () => window.NisliDev && window.NisliDev.pick(),
    forge: () => window.NisliDev && window.NisliDev.open('forge'),
    stockdev: () => toast('Chromium DevTools is the hidden fallback. It opens in the real browser'),
  };

  const shore = $('#shore');
  const ctx = $('#ctx');
  let ctxRun = [];
  let shoreTimer = 0;
  let reachTimer = 0;

  function closeCtx() {
    if (ctx.hidden) return;
    ctx.hidden = true;
    ctx.replaceChildren();
  }

  function openCtx(items, x, y) {
    closePanel();
    ctxRun = [];
    ctx.innerHTML = items
      .map(it => {
        if (it === '-') return '<hr>';
        ctxRun.push(it[2]);
        return `<button type="button" role="menuitem" data-i="${ctxRun.length - 1}"${it[3] ? ' disabled' : ''}><span>${esc(it[0])}</span>${it[1] ? `<kbd>${esc(it[1])}</kbd>` : ''}</button>`;
      })
      .join('');
    ctx.hidden = false;
    const w = ctx.offsetWidth;
    const h = ctx.offsetHeight;
    ctx.style.left = clamp(x, 8, innerWidth - w - 8) + 'px';
    ctx.style.top = clamp(y, 8, innerHeight - h - 8) + 'px';
    ctx.getAnimations().forEach(a => a.cancel());
    ctx.animate([{ opacity: 0, filter: 'blur(10px)', transform: 'translateY(-6px) scale(.97)' }, { opacity: 1, filter: 'blur(0px)', transform: 'none' }], { duration: 220 * M(), easing: OUT });
  }

  function tabMenu(id, x, y) {
    const t = tabOf(id);
    if (!t) return;
    const w = sp();
    const shown = t.id === w.a || t.id === w.b;
    openCtx(
      [
        ['New tab', keyHint('newtab'), newTab],
        '-',
        ['Reload', keyHint('reload'), () => { show(id); reload(); }, !t.url],
        ['Duplicate', '', () => go(specOf(t), 'tab'), !t.url],
        [t.pinned ? 'Unpin tab' : 'Pin tab', keyHint('pin'), () => togglePin(id), !t.url],
        [t.muted ? 'Unmute tab' : 'Mute tab', '', () => { t.muted = !t.muted; render(); }, !t.url],
        [t.asleep ? 'Wake tab' : 'Put to sleep', '', () => {
          if (t.asleep) return show(id);
          if (shown) return toast('That tab is on screen, so it stays awake');
          t.asleep = true;
          render();
        }, !t.url],
        ['Open in split view', keyHint('split'), () => {
          w.b = id;
          w.focus = 'b';
          wake(t);
          render();
        }, shown],
        ['Move to new window', '', () => {
          if (w.tabs.length < 2) return toast('This is the only tab here');
          closeTab(id);
          if (t.url && !S.priv) S.closed.pop();
          toast(`${t.title} moved to its own window`);
        }],
        ...(S.priv ? [] : S.spaces.map((x, i) => x !== w && [`Move to ${x.name}`, '', () => moveTab(id, i)]).filter(Boolean)),
        '-',
        ['Close', keyHint('close'), () => closeTab(id)],
        ['Close other tabs', '', () => {
          for (const o of [...w.tabs]) if (o.id !== id && !o.pinned) closeTab(o.id);
        }],
      ],
      x,
      y + 8,
    );
  }

  function mainMenu() {
    const r = $('#logo').getBoundingClientRect();
    const flat = topTabs();
    openCtx(
      [
        ['New tab', keyHint('newtab'), newTab],
        ['New window', '', () => toast('A second window would open here')],
        [S.priv ? 'Close private window' : 'Private window', keyHint('private'), togglePrivate],
        ['Reopen closed tab', keyHint('reopen'), reopen],
        '-',
        ...(lay > 1
          ? S.cfg.rail_side === 'row'
            ? []
            : [[sidePin ? 'Fold the rail away' : 'Keep the rail open', keyHint('marks'), toggleMarks]]
          : lay
            ? []
            : [
                [S.cfg.marks_pinned ? 'Hide bookmarks until hover' : 'Keep bookmarks visible', keyHint('marks'), toggleMarks],
                [`Bookmarks: ${MODES[marksMode]}`, 'change', () => setMode({ a: 'b', b: 'c', c: 'd', d: 'a' }[marksMode])],
              ]),
        [sp().b ? 'Close split view' : 'Split view', keyHint('split'), toggleSplit],
        ['Sleep other tabs', keyHint('sleep'), sleepOthers],
        ['Manage workspaces', '', () => openSettings('spaces')],
        '-',
        ['Extensions', keyHint('exts'), () => togglePanel('ext')],
        ['Limits', keyHint('limits'), () => togglePanel('limits')],
        ['Settings', keyHint('settings'), () => openSettings()],
        ['Keyboard shortcuts', '', () => openSettings('keys')],
        ['Choose a logo', '', () => window.open('logos.html', '_blank')],
      ],
      flat ? r.left : r.right + 8,
      flat ? r.bottom + 6 : r.top,
    );
  }

  function markHTML(url, i) {
    const d = describe(url);
    return `<button class="bk" type="button" data-open="${esc(url)}" title="${esc(d.url)}" style="--i:${i}">${favHTML(d)}<span class="t">${esc(siteName(d.host))}</span></button>`;
  }

  function renderShore() {
    let i = 0;
    shore.innerHTML =
      '<h2>Bookmarks</h2><div class="bks">' +
      MARKS.map(m =>
        typeof m === 'string'
          ? markHTML(m, ++i)
          : `<span class="fd"><button class="bk fold" type="button" data-fold style="--i:${++i}"><span class="fav none">${ICON.folder}</span><span class="t">${esc(m[0])}</span></button><div class="kids">${m[1].map(u => markHTML(u, ++i)).join('')}</div></span>`,
      ).join('') +
      '</div>';
  }

  function closeFolds() {
    shore.querySelectorAll('.bk.fold.open').forEach(n => n.classList.remove('open'));
  }

  function setMode(k) {
    marksMode = k;
    localStorage.setItem('nisli-marks', k);
    closeShelf();
    setShore(false);
    syncShore();
    toast(`Bookmarks: ${MODES[k]}`);
  }

  const tileHTML = (url, i) => {
    const d = describe(url);
    return `<button class="mk" type="button" data-open="${esc(url)}" title="${esc(d.url)}" style="--i:${i}"><span class="mk-d">${favHTML(d)}</span><span class="mk-n">${esc(siteName(d.host))}</span></button>`;
  };

  function groupsHTML() {
    let i = 0;
    const loose = MARKS.filter(m => typeof m === 'string');
    const folders = MARKS.filter(m => typeof m !== 'string');
    return (
      `<div class="mk-grid">${loose.map(u => tileHTML(u, ++i)).join('')}</div>` +
      folders.map(f => `<div class="mk-head" style="--i:${++i}">${ICON.folder}<span>${esc(f[0])}</span></div><div class="mk-grid">${f[1].map(u => tileHTML(u, ++i)).join('')}</div>`).join('')
    );
  }

  const shelf = el('div', 'shelf');
  shelf.id = 'shelf';
  shelf.inert = true;
  document.body.append(shelf);

  function openShelf() {
    closeCtx();
    closePanel();
    shelf.innerHTML = `<h2>Bookmarks</h2>${groupsHTML()}`;
    const r = $('#marksBtn').getBoundingClientRect();
    shelf.style.right = Math.max(10, innerWidth - r.right - 4) + 'px';
    shelf.inert = false;
    void shelf.offsetWidth;
    shelf.classList.add('open');
    $('#marksBtn').setAttribute('aria-expanded', 'true');
  }

  function closeShelf() {
    if (!shelf.classList.contains('open')) return;
    shelf.classList.remove('open');
    shelf.inert = true;
    $('#marksBtn').setAttribute('aria-expanded', 'false');
  }

  shelf.addEventListener('click', e => {
    const b = e.target.closest('[data-open]');
    if (!b) return;
    closeShelf();
    go(b.dataset.open, e.ctrlKey || e.shiftKey ? 'tab' : 'here');
  });

  addEventListener('pointerdown', e => {
    if (!e.target.closest('#shelf, #marksBtn')) closeShelf();
  }, true);

  addEventListener('keydown', e => {
    if (e.key === 'Escape') closeShelf();
  }, true);

  const dock = el('div', 'dock');
  dock.id = 'dock';
  document.body.append(dock);
  let dockTimer = 0;

  function renderDock() {
    let i = 0;
    const one = u => {
      const d = describe(u);
      return `<button class="dk" type="button" data-open="${esc(u)}" style="--i:${++i}">${favHTML(d)}<span class="dk-n">${esc(siteName(d.host))}</span></button>`;
    };
    dock.innerHTML =
      '<div class="dk-in">' +
      MARKS.map(m =>
        typeof m === 'string'
          ? one(m)
          : `<span class="dk-f"><button class="dk fold" type="button" data-fan style="--i:${++i}"><span class="fav none">${ICON.folder}</span><span class="dk-n">${esc(m[0])}</span></button><span class="dk-fan">${m[1]
              .map((u, n) => {
                const d = describe(u);
                return `<button class="dk-leaf" type="button" data-open="${esc(u)}" style="--n:${m[1].length - 1 - n}">${favHTML(d)}<span>${esc(siteName(d.host))}</span></button>`;
              })
              .join('')}</span></span>`,
      ).join('') +
      '</div>';
  }

  function setDock(on) {
    body.classList.toggle('dock-up', on);
    if (!on) dock.querySelectorAll('.dk-f.open').forEach(n => n.classList.remove('open'));
  }

  dock.addEventListener('click', e => {
    const f = e.target.closest('[data-fan]');
    if (f) {
      const box = f.parentElement;
      const was = box.classList.contains('open');
      dock.querySelectorAll('.dk-f.open').forEach(n => n.classList.remove('open'));
      return box.classList.toggle('open', !was);
    }
    const b = e.target.closest('[data-open]');
    if (!b) return;
    setDock(false);
    go(b.dataset.open, e.ctrlKey || e.shiftKey ? 'tab' : 'here');
  });

  function setFold(k) {
    fold = k;
    localStorage.setItem('nisli-fold', k);
    syncShore();
    toast(`Folded bookmarks: ${FOLDS[k]}`);
  }

  function syncShore() {
    const flat = topTabs();
    const row = !flat || marksMode === 'a';
    const kept = S.cfg.marks_pinned && flat && row;
    const t = active();
    const home = !!t && !t.url && !sp().b;
    for (const k in FOLDS) body.classList.toggle('fold-' + k, k === fold);
    for (const k in MODES) body.classList.toggle('marks-' + k, flat && k === marksMode);
    body.classList.toggle('dock-home', flat && marksMode === 'c' && home);
    body.classList.toggle('shore-pinned', kept);
    body.classList.toggle('shore-home', home && !kept && row);
    body.classList.toggle('shore-open', row && (kept || S.shore || home));
    if (flat && !body.classList.contains('shore-open')) closeFolds();
    T.shore = lay > 1 ? (sideHot && !sidePin && S.cfg.rail_side !== 'row' ? 1 : 0) : S.shore && !kept && !home && !flat ? 1 : 0;
    $('#marksBtn').title = `${S.cfg.marks_pinned ? 'Hide bookmarks until hover' : 'Keep bookmarks visible'}   ${keyHint('marks')}`;
  }

  function setShore(on) {
    if (S.shore === on) return;
    S.shore = on;
    syncShore();
  }

  function toggleMarks() {
    if (lay > 1) {
      if (S.cfg.rail_side === 'row') return;
      sidePin = !sidePin;
      return syncSide();
    }
    if (topTabs() && marksMode === 'b') return shelf.classList.contains('open') ? closeShelf() : openShelf();
    if (topTabs() && marksMode === 'c') return setDock(!body.classList.contains('dock-up'));
    if (topTabs() && marksMode === 'd') return openBar();
    setCfg({ marks_pinned: !S.cfg.marks_pinned });
    if (!topTabs()) setShore(true);
    syncShore();
  }

  ctx.addEventListener('click', e => {
    const b = e.target.closest('[data-i]');
    if (!b) return;
    const run = ctxRun[Number(b.dataset.i)];
    closeCtx();
    if (run) run();
  });

  addEventListener('pointerdown', e => {
    if (!ctx.hidden && !e.target.closest('#ctx, #logo')) closeCtx();
  }, true);

  addEventListener('keydown', e => {
    if (e.key === 'Escape') closeCtx();
  }, true);

  $('#logo').addEventListener('click', () => (ctx.hidden ? mainMenu() : closeCtx()));
  $('#navbar').addEventListener('click', e => {
    const b = e.target.closest('[data-nav]');
    if (!b) return;
    if (b.dataset.nav === 'reload') reload();
    else hop(b.dataset.nav === 'back' ? -1 : 1);
  });
  $('#marksBtn').addEventListener('click', toggleMarks);

  shore.addEventListener('click', e => {
    const f = e.target.closest('[data-fold]');
    if (f) {
      const was = f.classList.contains('open');
      if (topTabs()) closeFolds();
      return f.classList.toggle('open', !was);
    }
    const b = e.target.closest('[data-open]');
    if (b) {
      if (topTabs()) closeFolds();
      go(b.dataset.open, e.ctrlKey || e.shiftKey ? 'tab' : 'here');
    }
  });

  addEventListener('pointerdown', e => {
    if (topTabs() && !e.target.closest('.fd')) closeFolds();
  }, true);

  shore.addEventListener('auxclick', e => {
    const b = e.target.closest('[data-open]');
    if (b && e.button === 1) go(b.dataset.open, 'tab');
  });

  let sidePin = lay === 3;
  let sideHot = false;
  let sideTimer = 0;
  let railPos = '';
  const openFolds = new Set();
  const markHost = u => describe(u).host;
  const isMarked = t => MARKS.some(m => (typeof m === 'string' ? markHost(m) === t.host : m[1].some(u => markHost(u) === t.host)));

  const layMark = (u, cls) => {
    const d = describe(u);
    return `<button class="${cls}" type="button" data-open="${esc(u)}" title="${esc(siteName(d.host))}">${favHTML(d)}<span class="sn">${esc(siteName(d.host))}</span></button>`;
  };

  function renderLayMarks() {
    if (lay === 1) {
      quick.innerHTML = MARKS.map(m =>
        typeof m === 'string'
          ? layMark(m, 'qb')
          : `<span class="qf"><button class="qb fold" type="button" data-qfold title="${esc(m[0])}"><span class="fav none">${ICON.folder}</span></button><div class="q-kids"><h3>${esc(m[0])}</h3>${m[1].map(u => layMark(u, 'qk')).join('')}</div></span>`,
      ).join('');
    } else if (lay > 1) {
      $('#sdBk').innerHTML = MARKS.map(m =>
        typeof m === 'string'
          ? layMark(m, 'si')
          : `<div class="sf${openFolds.has(m[0]) ? ' open' : ''}"><button class="si fold" type="button" data-sfold="${esc(m[0])}" title="${esc(m[0])}"><span class="fav none">${ICON.folder}</span><span class="sn">${esc(m[0])}</span><span class="sc">${m[1].length}</span></button><div class="sd-kids">${m[1].map(u => layMark(u, 'si')).join('')}</div></div>`,
      ).join('');
    }
  }

  function renderSideSpaces() {
    const box = lay > 1 && $('#sdWs');
    if (!box) return;
    box.innerHTML =
      S.spaces
        .map((w, i) => `<div class="si ws${i === S.ws && !S.priv ? ' on' : ''}" role="button" tabindex="0" data-ws="${i}" title="${esc(w.name)}   Alt ${i + 1}">${wsChip(w)}<span class="sn">${esc(w.name)}</span><button class="wm" type="button" data-wsedit="${i}" title="Edit name and icon" aria-label="Edit ${esc(w.name)}">${lu('ellipsis')}</button></div>`)
        .join('') + `<button class="si" type="button" data-newws title="New workspace"><span class="wq add">${ICON.plus}</span><span class="sn">New workspace</span></button>`;
    syncRowOverflow();
  }

  function syncSide() {
    const pos = S.cfg.rail_side;
    const tall = lay > 1 && pos !== 'row';
    if (lay > 1 && railPos !== pos) {
      railPos = pos;
      openFolds.clear();
      for (const k of ['right', 'left', 'row']) body.classList.toggle('rail-' + k, k === pos);
      renderLayMarks();
    }
    body.classList.toggle('side-pin', tall && sidePin);
    body.classList.toggle('side-wide', tall && (sidePin || sideHot));
    T.shore = tall && sideHot && !sidePin ? 1 : 0;
    syncRowOverflow();
    const b = $('[data-act="pin"]', side);
    if (!b) return;
    b.classList.toggle('on', sidePin);
    b.title = sidePin ? 'Fold the side panel away' : 'Keep the side panel open';
    $('.sn', b).textContent = sidePin ? 'Fold away' : 'Keep open';
  }

  function snapHome() {
    for (const home of document.querySelectorAll('.stage .home')) {
      for (const c of home.children) {
        c.style.translate = '';
        const r = c.getBoundingClientRect();
        const dx = Math.round(r.left) - r.left;
        const dy = Math.round(r.top) - r.top;
        if (dx || dy) c.style.translate = `${dx}px ${dy}px`;
      }
    }
  }

  function fitTabs() {
    if (!lay) return;
    const n = tabsEl.querySelectorAll('.tab:not(.gone)').length;
    if (!n) return;
    const gap = 4;
    const used = (pinsEl.children.length ? pinsEl.offsetWidth + gap : 0) + $('#newTab').offsetWidth + gap;
    const room = Math.floor(railBody.clientWidth) - used - gap * (n - 1);
    let w = clamp(Math.floor(room / n), 38, 200);
    let wa = w;
    if (w < 132) {
      wa = 132;
      w = n > 1 ? clamp(Math.floor((room - 132) / (n - 1)), 38, 200) : 132;
    }
    railBody.style.setProperty('--tw', w + 'px');
    railBody.style.setProperty('--twa', wa + 'px');
  }

  function syncRowOverflow() {
    fitTabs();
    const more = $('#sdMore');
    if (!more) return;
    for (const b of side.querySelectorAll('.si')) b.style.width = '';
    if (railPos === 'row') for (const b of side.querySelectorAll('.sd-ws > .si, .sd-bk > .si, .sd-bk > .sf > .si, .sd-foot > .si')) b.style.width = Math.ceil(b.getBoundingClientRect().width) + 'px';
    const kids = railPos === 'row' ? [...$('#sdBk').children] : [];
    more.hidden = !kids.some(n => n.offsetTop > kids[0].offsetTop);
  }

  function closeSideFolds() {
    openFolds.clear();
    side.querySelectorAll('.sf.open').forEach(n => n.classList.remove('open'));
  }

  const RAILS = { right: 'on the right', left: 'on the left', row: 'as a third row' };

  function moveRail(to) {
    const order = ['right', 'left', 'row'];
    const next = to || order[(order.indexOf(S.cfg.rail_side) + 1) % 3];
    setCfg({ rail_side: next });
    toast(`Rail ${RAILS[next]}`);
  }

  function closeQuick() {
    quick.querySelectorAll('.qf.open').forEach(n => n.classList.remove('open'));
  }

  function initLay() {
    if (!lay) return;
    if (lay > 1) {
      side.innerHTML = `<div class="sd-ws" id="sdWs"></div><i class="sd-sep"></i><div class="sd-bk" id="sdBk"></div><button class="si more" type="button" id="sdMore" title="More bookmarks" hidden><span class="gl">${lu('chevrons-right')}</span></button><i class="sd-sep"></i><div class="sd-foot"><button class="si" type="button" data-act="ext" title="Extensions   ${esc(keyHint('exts'))}"><span class="gl">${ICON.ext}</span><span class="sn">Extensions</span></button><button class="si" type="button" data-act="limits" title="Memory and processor limits   ${esc(keyHint('limits'))}"><span class="gl mt"><i><b id="ramBar2"></b></i><i><b id="cpuBar2"></b></i></span><span class="sn" id="ramText2"></span></button><button class="si" type="button" data-act="settings" title="Settings   ${esc(keyHint('settings'))}"><span class="gl">${ICON.gear}</span><span class="sn">Settings</span></button><button class="si" type="button" data-act="pin"><span class="gl">${ICON.dock}</span><span class="sn"></span></button></div>`;
      side.addEventListener('pointerenter', () => {
        clearTimeout(sideTimer);
        sideTimer = setTimeout(() => {
          sideHot = true;
          syncSide();
        }, 110);
      });
      side.addEventListener('pointerleave', () => {
        clearTimeout(sideTimer);
        sideTimer = setTimeout(() => {
          sideHot = false;
          syncSide();
        }, 260);
      });
      side.addEventListener('click', e => {
        const more = e.target.closest('#sdMore');
        if (more) {
          const first = $('#sdBk').firstElementChild;
          const items = [];
          for (const n of $('#sdBk').children) {
            if (n.offsetTop <= first.offsetTop) continue;
            const fold = n.classList.contains('sf') ? $('.sn', n).textContent + ': ' : '';
            for (const b of n.matches('[data-open]') ? [n] : n.querySelectorAll('[data-open]')) items.push([fold + $('.sn', b).textContent, '', () => go(b.dataset.open)]);
          }
          const r = more.getBoundingClientRect();
          return openCtx(items, r.right - 200, r.bottom);
        }
        const ed = e.target.closest('[data-wsedit]');
        if (ed) return openWsEdit(Number(ed.dataset.wsedit), ed.parentElement);
        const ws = e.target.closest('[data-ws]');
        if (ws) return switchWs(Number(ws.dataset.ws));
        const nw = e.target.closest('[data-newws]');
        if (nw) return openWsEdit(-1, nw);
        const f = e.target.closest('[data-sfold]');
        if (f) {
          const name = f.dataset.sfold;
          const was = openFolds.has(name);
          if (railPos === 'row') closeSideFolds();
          if (was) openFolds.delete(name);
          else openFolds.add(name);
          const kids = f.nextElementSibling;
          if (railPos === 'row') {
            const r = f.getBoundingClientRect();
            kids.style.left = clamp(r.left, 8, innerWidth - 232) + 'px';
            kids.style.top = r.bottom + 7 + 'px';
          }
          return f.parentElement.classList.toggle('open', !was);
        }
        const act = e.target.closest('[data-act]');
        if (act) {
          const k = act.dataset.act;
          if (k === 'pin') return toggleMarks();
          if (k === 'settings') {
            closePanel();
            return openSettings();
          }
          return togglePanel(k);
        }
        const b = e.target.closest('[data-open]');
        if (!b) return;
        if (railPos === 'row') closeSideFolds();
        go(b.dataset.open, e.ctrlKey || e.shiftKey ? 'tab' : 'here');
      });
      addEventListener('pointerdown', e => {
        if (railPos === 'row' && !e.target.closest('.sf')) closeSideFolds();
      }, true);
      addEventListener('keydown', e => {
        if (e.key === 'Escape' && railPos === 'row') closeSideFolds();
      }, true);
      side.addEventListener('contextmenu', e => {
        const ws = e.target.closest('[data-ws]');
        if (!ws) return;
        e.preventDefault();
        wsMenu(Number(ws.dataset.ws), e.clientX, e.clientY + 8);
      });
      side.addEventListener('dblclick', e => {
        const ws = e.target.closest('[data-ws]');
        if (ws) openWsEdit(Number(ws.dataset.ws), ws);
      });
      side.addEventListener('keydown', e => {
        const ws = e.target.closest('[data-ws]');
        if (ws && e.target === ws && (e.key === 'Enter' || e.key === ' ')) {
          e.preventDefault();
          switchWs(Number(ws.dataset.ws));
        }
      });
      side.addEventListener('auxclick', e => {
        const b = e.target.closest('[data-open]');
        if (b && e.button === 1) go(b.dataset.open, 'tab');
      });
    }
    quick.addEventListener('click', e => {
      const f = e.target.closest('[data-qfold]');
      if (f) {
        const box = f.parentElement;
        const was = box.classList.contains('open');
        closeQuick();
        return box.classList.toggle('open', !was);
      }
      const b = e.target.closest('[data-open]');
      if (!b) return;
      closeQuick();
      go(b.dataset.open, e.ctrlKey || e.shiftKey ? 'tab' : 'here');
    });
    quick.addEventListener('auxclick', e => {
      const b = e.target.closest('[data-open]');
      if (b && e.button === 1) go(b.dataset.open, 'tab');
    });
    addEventListener('pointerdown', e => {
      if (!e.target.closest('.qf')) closeQuick();
    }, true);
    addEventListener('keydown', e => {
      if (e.key === 'Escape') closeQuick();
    }, true);
    $('#omGo').addEventListener('click', () => RUN.address());
    $('#star').addEventListener('click', () => {
      const t = active();
      if (!t || !t.url) return;
      if (isMarked(t)) {
        for (let i = MARKS.length - 1; i >= 0; i--) {
          const m = MARKS[i];
          if (typeof m !== 'string') m[1] = m[1].filter(u => markHost(u) !== t.host);
          else if (markHost(m) === t.host) MARKS.splice(i, 1);
        }
        toast(`${siteName(t.host)} removed from bookmarks`);
      } else {
        const at = MARKS.findIndex(m => typeof m !== 'string');
        MARKS.splice(at < 0 ? MARKS.length : at, 0, t.url);
        toast(`${siteName(t.host)} saved to bookmarks`);
      }
      renderLayMarks();
      renderRail();
      syncRowOverflow();
    });
    renderLayMarks();
    syncSide();
    addEventListener('resize', syncRowOverflow);
    addEventListener('resize', snapHome);
    stage.addEventListener('transitionend', e => {
      if (e.target.classList.contains('pane')) snapHome();
    });
    if (document.fonts) document.fonts.ready.then(syncRowOverflow);
  }

  let capture = null;

  addEventListener('keydown', e => {
    if (vault.open) {
      e.preventDefault();
      vaultKey(e);
      return;
    }
    if (capture) {
      e.preventDefault();
      captureKey(e);
      return;
    }
    if (e.key === 'Escape' && panelOpen && !bar.open) return closePanel();
    const mods = modsOf(e);
    const fkey = /^F\d+$/.test(e.code);
    if ((!mods && !fkey) || (mods === 'Shift+' && !fkey) || MOD_CODES.includes(e.code)) return;
    const combo = mods + e.code;
    const alt = { 'Alt+KeyI': 'devtools', 'Alt+KeyC': 'picker', 'Alt+KeyF': 'forge' }[combo];
    if (alt && !bar.open && !ACTIONS.some(a => keyOn(a[0]) && comboOf(a[0]) === combo)) {
      e.preventDefault();
      return RUN[alt]();
    }
    const digit = e.code.match(/^Digit([1-9])$/);
    const hit = ACTIONS.find(a => keyOn(a[0]) && (comboOf(a[0]) === combo || (digit && a[0] === 'ws' && comboOf('ws') === mods + 'Digit')));
    if (!hit || (bar.open && hit[0] !== 'bar')) return;
    e.preventDefault();
    if (hit[0] === 'ws') switchWs(Number(digit[1]) - 1);
    else RUN[hit[0]]();
  });

  addEventListener('pointermove', e => {
    if (!bar.open && !vault.open && !stage.classList.contains('dragging')) {
      const flat = topTabs();
      const edge = innerWidth - e.clientX;
      const y = e.clientY;
      const over = !!(e.target.closest && e.target.closest('#shore'));
      const reach = fold === 'a' ? 26 : fold === 'b' ? 9 : 13;
      if (flat && marksMode === 'c') {
        const up = body.classList.contains('dock-up');
        const close = !!(e.target.closest && e.target.closest('#dock')) || y >= innerHeight - (up ? 96 : 10);
        if (close) {
          clearTimeout(dockTimer);
          dockTimer = 0;
          if (!up) setDock(true);
        } else if (up && !dockTimer) {
          dockTimer = setTimeout(() => {
            dockTimer = 0;
            setDock(false);
          }, 320);
        }
      }
      const near = !flat
        ? edge <= (S.shore ? 252 : 8)
        : marksMode !== 'a' || !(S.pinned || body.classList.contains('rail-open'))
          ? false
          : S.shore
            ? over || (y >= STRIP - 2 && y <= STRIP + 46)
            : y >= STRIP && y <= STRIP + reach && (fold !== 'c' || Math.abs(e.clientX - innerWidth / 2) <= 34);
      if (!near) {
        clearTimeout(reachTimer);
        reachTimer = 0;
      }
      if (near && flat && !S.shore) {
        if (!reachTimer) {
          reachTimer = setTimeout(() => {
            reachTimer = 0;
            setShore(true);
          }, 110);
        }
      } else if (near) {
        clearTimeout(shoreTimer);
        shoreTimer = 0;
        setShore(true);
      } else if (S.shore && !shoreTimer) {
        shoreTimer = setTimeout(() => {
          shoreTimer = 0;
          setShore(false);
        }, 260);
      }
    }
    if (S.pinned || bar.open || vault.open || stage.classList.contains('dragging')) return;
    hovering = (topTabs() ? e.clientY : e.clientX) <= (S.peek ? (topTabs() ? STRIP + 26 : S.cfg.tabs_width + 28) : 10);
    if (hovering) {
      clearTimeout(leaveTimer);
      leaveTimer = 0;
      clearTimeout(flashTimer);
      peek(true);
    } else if (S.peek && !leaveTimer) {
      leaveTimer = setTimeout(() => {
        leaveTimer = 0;
        if (!hovering) peek(false);
      }, 240);
    }
  });

  root.addEventListener('pointerleave', () => {
    hovering = false;
    T.mouse[2] = 0;
    if (S.peek && !leaveTimer) {
      leaveTimer = setTimeout(() => {
        leaveTimer = 0;
        if (!hovering) peek(false);
      }, 240);
    }
  });

  $('#veil').addEventListener('click', () => {
    if (vault.open) closeVault();
    else closeBar();
  });

  hint.addEventListener('click', () => openBar());
  $('#util').addEventListener('click', () => togglePanel('limits'));
  $('#extBtn').addEventListener('click', () => togglePanel('ext'));
  $('#gear').addEventListener('click', () => {
    closePanel();
    openSettings();
  });
  $('#panel .limits').outerHTML = limitsHTML();
  wireControls($('#panel'));

  $('#panel').addEventListener('click', e => {
    const b = e.target.closest('[data-sleep]');
    const t = b && tabOf(b.dataset.sleep);
    if (!t) return;
    const w = sp();
    if (t.id === w.a || t.id === w.b) return toast('That tab is on screen, so it stays awake');
    t.asleep = true;
    render();
    paintHot();
  });

  $('#extPanel').addEventListener('click', e => {
    const tg = e.target.closest('[data-ext]');
    if (tg) {
      const x = S.exts[Number(tg.dataset.ext)];
      x.on = !x.on;
      paintExts();
    } else if (e.target.closest('#extMore')) {
      closePanel();
      go('chromewebstore.google.com', 'tab');
    }
  });

  addEventListener('pointerdown', e => {
    if (panelOpen && !e.target.closest('.panel, #util, #extBtn, [data-act]')) closePanel();
  });
  $('#newTab').addEventListener('click', newTab);

  stage.addEventListener('click', e => {
    const a = e.target.closest('[data-open]');
    if (a) return go(a.dataset.open, e.shiftKey || e.ctrlKey ? 'tab' : 'here');
    const r = e.target.closest('[data-run]');
    if (r && RUN[r.dataset.run]) RUN[r.dataset.run]();
  });

  for (const slot of ['a', 'b']) {
    panes[slot].addEventListener('click', e => {
      const b = e.target.closest('[data-pb]');
      if (b) paneAct(slot, b.dataset.pb);
    });
    panes[slot].addEventListener('pointerdown', () => {
      const w = sp();
      if (!w.b || w.focus === slot) return;
      w.focus = slot;
      renderRail();
      panes.a.classList.toggle('focus', slot === 'a');
      panes.b.classList.toggle('focus', slot === 'b');
    });
  }

  $('#divider').addEventListener('dblclick', () => {
    const w = sp();
    if (!w.b) return;
    w.ratio = 0.5;
    render();
  });

  $('#divider').addEventListener('pointerdown', e => {
    const w = sp();
    if (!w.b) return;
    e.preventDefault();
    e.stopPropagation();
    stage.classList.add('dragging');
    const move = ev => {
      const r = stage.getBoundingClientRect();
      w.ratio = clamp((ev.clientX - r.left) / r.width, 0.22, 0.78);
      panes.a.style.setProperty('--g', w.ratio);
      panes.b.style.setProperty('--g', 1 - w.ratio);
    };
    const up = () => {
      stage.classList.remove('dragging');
      removeEventListener('pointermove', move);
      removeEventListener('pointerup', up);
    };
    addEventListener('pointermove', move);
    addEventListener('pointerup', up);
  });

  setInterval(() => {
    const w = sp();
    const t0 = now();
    let changed = false;
    for (const x of allSpaces()) {
      for (const t of x.tabs) {
        if (t.asleep || t.pinned || !t.url) continue;
        if (x === w) {
          if (t.id === w.a || t.id === w.b) continue;
          if (t0 - t.last > S.cfg.sleep_after_minutes * 60000) {
            t.asleep = true;
            changed = true;
          }
        } else if (t0 - x.left > S.cfg.sleep_workspace_minutes * 60000) {
          t.asleep = true;
          changed = true;
        }
      }
    }
    if (changed) render();
  }, 5000);

  back = makeFog($('#fogBack'), false);
  front = back && makeFog($('#fogFront'), true);
  if (back) body.classList.add('gl');
  else T.thick = F.thick = 0;

  initLay();
  load();
  const urlRail = new URLSearchParams(location.search).get('rail');
  if (RAILS[urlRail]) S.cfg.rail_side = urlRail;
  const urlSwitch = new URLSearchParams(location.search).get('switch');
  if (CHOICES.ws_switch.some(c => c[1] === urlSwitch)) S.cfg.ws_switch = urlSwitch;
  const urlMotion = Number(new URLSearchParams(location.search).get('motion'));
  if (urlMotion > 0) S.cfg.motion = urlMotion;
  if (window.NisliDev) window.NisliDev.attach({ S, sp, active, tabOf, lu, esc, el, toast, openCtx, closeCtx, render, go, show, setCfg, M, OUT, RUN, ICON, favHTML, clamp, keyHint, openBar, panes, stage, hash, rng });
  apply();
  renderShore();
  renderDock();
  syncShore();
  const paintLogo = () => {
    const id = window.NISLI_LOGOS.current();
    $('#logo').innerHTML = window.NISLI_LOGOS.svg(id, { uid: 'top' });
    $('#tabIcon').href = 'data:image/svg+xml,' + encodeURIComponent(window.NISLI_LOGOS.svg(id, { uid: 'tab', tile: true }));
  };
  paintLogo();
  addEventListener('storage', e => {
    if (e.key === 'nisli-logo') paintLogo();
  });
  $('#extBtn').title = `Extensions   ${keyHint('exts')}`;
  $('#gear').title = `Settings   ${keyHint('settings')}`;
  $('#newTab').title = `New tab   ${keyHint('newtab')}`;
  hint.title = 'Search, go anywhere, run a command';
  cpuTick();
  setInterval(cpuTick, 1100);
  nextFrame(frame);
  setTimeout(() => {
    body.classList.remove('boot');
    T.thick = 0;
  }, 60);

  if (shot) {
    const login = () => sp().tabs.find(t => t.kind === 'login');
    const scenes = {
      ...(window.NisliDev ? window.NisliDev.scenes : {}),
      bar: () => openBar(),
      query: () => {
        openBar();
        q.value = 'spl';
        renderResults();
      },
      rail: () => {
        setCfg({ tabs: 'peek' });
        hovering = true;
        peek(true);
      },
      left: () => setCfg({ tabs_side: 'left' }),
      leftpeek: () => {
        setCfg({ tabs_side: 'left', tabs: 'peek' });
        hovering = true;
        peek(true);
      },
      split: toggleSplit,
      ws: () => switchWs(2),
      mid: () => {
        switchWs(2);
        const iv = setInterval(() => {
          const a = place.firstElementChild && place.firstElementChild.getAnimations()[0];
          if (!a || a.currentTime < 300) return;
          clearInterval(iv);
          for (const x of document.getAnimations()) x.pause();
          clearTimeout(thinTimer);
        }, 10);
      },
      private: togglePrivate,
      settings: () => openSettings('look'),
      'set-tabs': () => openSettings('tabs'),
      'set-limits': () => openSettings('limits'),
      'set-keys': () => openSettings('keys'),
      'set-search': () => openSettings('search'),
      'set-vault': () => openSettings('vault'),
      'set-marks': () => openSettings('marks'),
      'set-data': () => openSettings('data'),
      panel: () => togglePanel('limits'),
      exts: () => togglePanel('ext'),
      site: () => show(sp().tabs[2].id),
      light: () => show(sp().tabs[3].id),
      rowopen: () => {
        show(sp().tabs[3].id);
        setShore(true);
        document.querySelector('.bk.fold').classList.add('open');
      },
      shelf: () => {
        show(sp().tabs[3].id);
        openShelf();
      },
      dock: () => {
        show(sp().tabs[3].id);
        setDock(true);
        dock.querySelector('.dk-f').classList.add('open');
      },
      barmarks: () => {
        show(sp().tabs[3].id);
        openBar();
      },
      quick: () => {
        show(sp().tabs[3].id);
        const f = quick.querySelector('.qf');
        if (f) f.classList.add('open');
      },
      side: () => {
        show(sp().tabs[3].id);
        sideHot = true;
        openFolds.add('Dev');
        renderLayMarks();
        syncSide();
      },
      lightshore: () => {
        show(sp().tabs[3].id);
        setShore(true);
      },
      video: () => {
        switchWs(2);
      },
      shore: () => {
        show(sp().tabs[2].id);
        setShore(true);
        document.querySelector('.bk.fold').classList.add('open');
      },
      marks: () => {
        show(sp().tabs[2].id);
        toggleMarks();
      },
      menu: () => mainMenu(),
      ctx: () => {
        show(sp().tabs[2].id);
        tabMenu(sp().tabs[4].id, 640, 30);
      },
      vault: () => {
        show(login().id);
        fillPassword();
        vault.pin = '12';
        paintVault();
      },
    };
    const pick = THEMES.find(t => 'theme-' + t.id === shot);
    setTimeout(() => (pick ? setCfg({ theme: pick.id, accent: pick.accent }) : (scenes[shot] || (() => {}))()), 900);
  } else {
    setTimeout(() => flash(2200), 700);
  }
})();
