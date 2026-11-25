struct Air {
    view: vec4f,
    deep: vec4f,
    fog: vec4f,
    lamp: vec4f,
    warm: vec4f,
}

@group(0) @binding(0) var<uniform> air: Air;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    let p = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4f(p * 2.0 - 1.0, 0.0, 1.0);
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
    return mix(
        mix(hash(i), hash(i + vec2f(1.0, 0.0)), u.x),
        mix(hash(i + vec2f(0.0, 1.0)), hash(i + vec2f(1.0, 1.0)), u.x),
        u.y,
    );
}

fn fbm(q: vec2f) -> f32 {
    var p = q;
    var v = 0.0;
    var a = 0.5;
    let m = mat2x2f(1.6, 1.2, -1.2, 1.6);
    for (var i = 0; i < 5; i++) {
        v += a * noise(p);
        p = m * p;
        a *= 0.5;
    }
    return v;
}

fn field(p: vec2f, t: f32) -> f32 {
    let q = vec2f(fbm(p + vec2f(0.0, t * 0.05)), fbm(p + vec2f(5.2, 1.3) - vec2f(t * 0.04, 0.0)));
    let r = vec2f(fbm(p + 3.0 * q + vec2f(1.7, 9.2) + t * 0.03), fbm(p + 3.0 * q + vec2f(8.3, 2.8) - t * 0.025));
    return fbm(p + 2.6 * r);
}

fn glow(uv: vec2f, c: vec2f, a: vec2f, r: f32) -> f32 {
    let d = (uv - c) * a;
    return exp(-dot(d, d) / r);
}

@fragment
fn fs(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    let uv = pos.xy / air.view.xy;
    let a = vec2f(air.view.x / air.view.y, 1.0);
    let p = uv * a * 1.7;
    let d = field(p, air.view.z);
    let thick = air.lamp.w;
    let fog = smoothstep(0.22 - 0.1 * thick, 0.82 - 0.2 * thick, d);
    let scatter = 0.3 + 1.15 * fog;
    let lamp = glow(uv, air.lamp.xy, a, 0.004) * 1.2 + glow(uv, air.lamp.xy, a, 0.05) * 0.5;
    let light = air.warm.rgb * lamp * air.lamp.z * scatter * 0.55;
    let col = mix(air.deep.rgb, air.fog.rgb, clamp(fog * (0.82 + 0.08 * thick) * air.deep.a, 0.0, 1.0)) + light * air.deep.a;
    return vec4f(col, 1.0);
}
