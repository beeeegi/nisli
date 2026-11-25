struct View {
    size: vec2f,
    alpha: f32,
    time: f32,
}

@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var fog: texture_2d<f32>;
@group(0) @binding(2) var smooth_sampler: sampler;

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

@fragment
fn fs(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    let color = textureSampleLevel(fog, smooth_sampler, pos.xy * 0.5 / vec2f(textureDimensions(fog)), 0.0).rgb;
    let grain = (hash(pos.xy + fract(view.time) * 91.7) - 0.5) * 0.022;
    return vec4f(color + grain, 1.0);
}
