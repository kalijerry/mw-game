// V2 1×1 逐点卷积（支持从缩小一层的第二路输入最近邻上采样拼接）。
// 前面拼上：IN0、IN1、OUT（均为通道/4）。
struct Size { at: vec2<u32>, small: vec2<u32> }
@group(0) @binding(0) var<uniform> size: Size;
@group(0) @binding(1) var<storage, read> weights: array<vec4<f32>>;
@group(0) @binding(2) var<storage, read> first: array<vec2<u32>>;
@group(0) @binding(3) var<storage, read> second: array<vec2<u32>>;
@group(0) @binding(4) var<storage, read_write> result: array<vec2<u32>>;

fn unpack_v(v: vec2<u32>) -> vec4<f32> {
    return vec4<f32>(unpack2x16float(v.x), unpack2x16float(v.y));
}

@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    if any(id.xy >= size.at) { return; }
    var acc: array<vec4<f32>, OUT>;
    for (var o = 0u; o < OUT; o++) { acc[o] = weights[o]; }
    var at = OUT;
    let p = id.xy;
    let s = p * size.small / size.at;
    for (var g = 0u; g < IN0 + IN1; g++) {
        var v: vec4<f32>;
        if g < IN0 {
            v = unpack_v(first[(p.y * size.at.x + p.x) * IN0 + g]);
        } else {
            v = unpack_v(second[(s.y * size.small.x + s.x) * IN1 + g - IN0]);
        }
        for (var o = 0u; o < OUT; o++) {
            acc[o] += mat4x4<f32>(weights[at], weights[at + 1u], weights[at + 2u], weights[at + 3u]) * v;
            at += 4u;
        }
    }
    let base = (p.y * size.at.x + p.x) * OUT;
    for (var o = 0u; o < OUT; o++) {
        let x = max(acc[o], acc[o] * 0.1);
        result[base + o] = vec2<u32>(pack2x16float(x.xy), pack2x16float(x.zw));
    }
}
