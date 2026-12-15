struct View {
    size: vec2f,
    alpha: f32,
    time: f32,
}

@group(0) @binding(0) var<uniform> view: View;

struct Instance {
    @location(0) rect: vec4f,
    @location(1) fill: vec4f,
    @location(2) line: vec4f,
    @location(3) params: vec4f,
}

struct Varying {
    @builtin(position) pos: vec4f,
    @location(0) local: vec2f,
    @location(1) half: vec2f,
    @location(2) fill: vec4f,
    @location(3) line: vec4f,
    @location(4) params: vec4f,
}

@vertex
fn vs(@builtin(vertex_index) i: u32, in: Instance) -> Varying {
    let corner = vec2f(f32(i & 1u), f32((i >> 1u) & 1u));
    let grow = in.params.z * select(1.0, 1.5, in.params.w > 1.5) + 1.0;
    let p = in.rect.xy - vec2f(grow) + corner * (in.rect.zw + vec2f(grow * 2.0));
    var out: Varying;
    out.pos = vec4f(p.x / view.size.x * 2.0 - 1.0, 1.0 - p.y / view.size.y * 2.0, 0.0, 1.0);
    out.local = p - (in.rect.xy + in.rect.zw * 0.5);
    out.half = in.rect.zw * 0.5;
    out.fill = in.fill;
    out.line = in.line;
    out.params = in.params;
    return out;
}

fn hash(q: vec2f) -> f32 {
    let i = vec2i(floor(q + 0.5));
    var n = bitcast<u32>(i.x) * 0x9E3779B1u + bitcast<u32>(i.y) * 0x85EBCA77u;
    n ^= n >> 16u;
    n *= 0x7FEB352Du;
    n ^= n >> 15u;
    n *= 0x846CA68Bu;
    n ^= n >> 16u;
    return f32(n >> 8u) * (1.0 / 16777216.0);
}

fn noise(p: vec2f) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2f(1.0, 0.0)), u.x), mix(hash(i + vec2f(0.0, 1.0)), hash(i + vec2f(1.0, 1.0)), u.x), u.y);
}

@fragment
fn fs(in: Varying) -> @location(0) vec4f {
    let radius = min(in.params.x, min(in.half.x, in.half.y));
    let q = abs(in.local) - in.half + vec2f(radius);
    var d = length(max(q, vec2f(0.0))) + min(max(q.x, q.y), 0.0) - radius;
    if (in.params.w > 1.5) {
        let p = in.pos.xy * 0.0055;
        let drift = view.time * 0.05;
        let n = noise(p + vec2f(0.0, drift)) * 0.72 + noise(p * 2.3 - vec2f(drift, 0.0)) * 0.28;
        d += (n - 0.5) * in.params.z * 0.95;
    }
    let soft = max(0.5, in.params.z);
    let cover = 1.0 - smoothstep(-soft, soft, d);
    let band = smoothstep(-in.params.y - 0.5, -in.params.y + 0.5, d) * step(0.001, in.params.y);
    let edge = in.line.a * band;
    let lit = in.fill.a * (1.0 - edge) + edge;
    var c = vec4f((in.fill.rgb * in.fill.a * (1.0 - edge) + in.line.rgb * edge) / max(lit, 0.0001), lit);
    if (in.params.w > 0.5 && in.params.w < 1.5) {
        let along = in.local.x / max(in.half.x, 1.0) * 0.5 + 0.5;
        let head = fract(view.time * 0.85) * 1.6 - 0.3;
        c.a *= 0.18 + 0.82 * (1.0 - smoothstep(0.0, 0.34, abs(along - head)));
    }
    let a = c.a * cover * view.alpha;
    return vec4f(c.rgb * a, a);
}
