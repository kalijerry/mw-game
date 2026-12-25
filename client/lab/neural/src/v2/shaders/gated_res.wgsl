// 轻量门控深度可分离残差块：DW3x3(DILATION) -> PW1x1(C -> 2C) -> x + LeakyReLU(u, 0.1) * sigmoid(v)。
// 前面拼上 GROUPS（通道/4）与 DILATION（1 或 2）。
struct Size { at: vec2<u32>, small: vec2<u32> }
@group(0) @binding(0) var<uniform> size: Size;
// 权重布局：[dw_bias: GROUPS, dw_w: 9 * GROUPS, pw_bias: 2*GROUPS, pw_w: GROUPS * 2*GROUPS * 4]
@group(0) @binding(1) var<storage, read> weights: array<vec4<f32>>;
@group(0) @binding(2) var<storage, read> source: array<vec2<u32>>;
@group(0) @binding(3) var<storage, read_write> result: array<vec2<u32>>;

fn unpack_v(v: vec2<u32>) -> vec4<f32> {
    return vec4<f32>(unpack2x16float(v.x), unpack2x16float(v.y));
}

@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    if any(id.xy >= size.at) { return; }
    var dw: array<vec4<f32>, GROUPS>;
    for (var g = 0u; g < GROUPS; g++) { dw[g] = weights[g]; }
    var at = GROUPS;
    for (var ty = 0; ty < 3; ty++) {
        for (var tx = 0; tx < 3; tx++) {
            let p = vec2<i32>(id.xy) + vec2<i32>(tx - 1, ty - 1) * i32(DILATION);
            if any(p < vec2(0)) || any(p >= vec2<i32>(size.at)) {
                at += GROUPS;
                continue;
            }
            let base = (u32(p.y) * size.at.x + u32(p.x)) * GROUPS;
            for (var g = 0u; g < GROUPS; g++) {
                dw[g] += unpack_v(source[base + g]) * weights[at];
                at += 1u;
            }
        }
    }
    var val: array<vec4<f32>, GROUPS>;
    var gate: array<vec4<f32>, GROUPS>;
    for (var o = 0u; o < GROUPS; o++) {
        val[o] = weights[at + o];
        gate[o] = weights[at + GROUPS + o];
    }
    at += 2u * GROUPS;
    for (var g = 0u; g < GROUPS; g++) {
        let v = dw[g];
        for (var o = 0u; o < GROUPS; o++) {
            val[o] += mat4x4<f32>(weights[at], weights[at + 1u], weights[at + 2u], weights[at + 3u]) * v;
            at += 4u;
        }
        for (var o = 0u; o < GROUPS; o++) {
            gate[o] += mat4x4<f32>(weights[at], weights[at + 1u], weights[at + 2u], weights[at + 3u]) * v;
            at += 4u;
        }
    }
    let idx = (id.y * size.at.x + id.x) * GROUPS;
    for (var o = 0u; o < GROUPS; o++) {
        let x = unpack_v(source[idx + o]);
        let u = max(val[o], val[o] * 0.1);
        let s = vec4<f32>(1.) / (vec4<f32>(1.) + exp(-clamp(gate[o], vec4(-20.), vec4(20.))));
        let y = x + u * s;
        result[idx + o] = vec2<u32>(pack2x16float(y.xy), pack2x16float(y.zw));
    }
}
