// Copyright 2025-2026 Arm Limited and/or its affiliates. SPDX-License-Identifier: MIT
// Port of NSS v1 HIGH / MID compute stages. See LICENSE.txt for distribution terms.
// The game applies jitter to geometry, so the sampling displacement is -jitter.
struct Params {
    jitter: vec2f, valid: f32, hdr: f32,
    near: f32, far: f32, half_fovy_tan: f32, reserved: f32,
}
@group(0) @binding(0) var<uniform> p: Params;
@group(0) @binding(1) var color: texture_2d<f32>;
@group(0) @binding(2) var motion: texture_2d<f32>;
@group(0) @binding(3) var exposure: texture_2d<f32>;
@group(0) @binding(4) var history: texture_2d<f32>;
@group(0) @binding(5) var linear_clamp: sampler;
@group(0) @binding(6) var<storage, read> temporal: array<u32>;

fn offset(xy: vec2i, size: vec2i) -> u32 {
    let c = clamp(xy, vec2i(0), size - 1);
    return u32(c.y * size.x + c.x);
}

// Temporal controls and derivative are SNORM8. Read packed storage buffers
// with the same bilinear footprint as a linear-clamp texture sampler.
fn corners(pos: vec2f, size: vec2i) -> vec4u {
    let a = vec2i(floor(pos));
    return vec4u(offset(a, size), offset(a + vec2i(1,0), size),
                 offset(a + vec2i(0,1), size), offset(a + vec2i(1,1), size));
}
fn bilinear(data: vec4u, f: vec2f) -> vec4f {
    return mix(mix(unpack4x8snorm(data.x), unpack4x8snorm(data.y), f.x),
               mix(unpack4x8snorm(data.z), unpack4x8snorm(data.w), f.x), f.y);
}
fn feedback(ids: vec4u, f: vec2f) -> vec4f {
    let raw = vec4u(temporal[ids.x], temporal[ids.y], temporal[ids.z], temporal[ids.w]);
    return bilinear(raw, f) * 0.5 + 0.5;
}

fn gain() -> f32 {
    let e = textureLoad(exposure, vec2i(0), 0).x;
    return select(1., e, p.hdr > 0. && e > 0.);
}
fn encode(c: vec3f, e: f32) -> vec3f {
    if p.hdr < 0.5 { return saturate(c); }
    let x = clamp(c * e, vec3f(0.), vec3f(65504.));
    return x / (1. + max(x.r, max(x.g, x.b)));
}

override mid: bool = false;
fn logical(size: vec2i) -> vec2i { return size / select(1, 2, mid); }
fn padded(size: vec2i) -> vec2i { return ((logical(size) + 7) / 8) * 8; }
