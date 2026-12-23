// 小滤波网络的三步与合成。权重排布：静止滤波器、走动滤波器各 1036 个，再接融合门 97 个。
// 单个滤波器：卷积0(16×24) 偏置16，逐通道3×3(16×9) 偏置16，卷积4(16×16) 偏置16，卷积6(12×16) 偏置12。

@group(0) @binding(1) var<storage, read> features: array<array<u32, 12>>;
@group(0) @binding(2) var<storage, read> weights: array<f32>;
@group(0) @binding(3) var<storage, read_write> first: array<array<u32, 8>>;
@group(0) @binding(4) var<storage, read> first_in: array<array<u32, 8>>;
@group(0) @binding(5) var<storage, read_write> mid: array<array<u32, 6>>;

const FILTER = 1036u;
const DEPTHWISE = 400u;
const MIX = 560u;
const LAST = 832u;

fn base() -> u32 {
    return frame.flags.y * FILTER;
}

fn feature(at: u32, k: u32) -> f32 {
    return unpack2x16float(features[at][k / 2u])[k % 2u];
}

@compute @workgroup_size(8, 8)
fn layer1(@builtin(global_invocation_id) id: vec3u) {
    if (id.x >= frame.size.z || id.y >= frame.size.w) {
        return;
    }
    let at = id.y * frame.size.z + id.x;
    var v: array<f32, 24>;
    for (var k = 0u; k < 24u; k++) {
        v[k] = feature(at, k);
    }
    var x: array<f32, 24>;
    for (var k = 0; k < 3; k++) {
        let a = v[k];
        let b = v[3 + k];
        let c = v[6 + k];
        let d = v[9 + k];
        x[k] = (a - b) * 9.0;
        x[3 + k] = b * 2.0 - 1.0;
        x[6 + k] = (c - b) * 9.0;
        x[9 + k] = (d - c) * 12.0;
    }
    for (var k = 12; k < 24; k++) {
        x[k] = v[k];
    }
    let w = base();
    var out: array<f32, 16>;
    for (var o = 0u; o < 16u; o++) {
        var sum = weights[w + 384u + o];
        for (var i = 0u; i < 24u; i++) {
            sum += weights[w + o * 24u + i] * x[i];
        }
        out[o] = leaky(sum, 0.12);
    }
    var packed: array<u32, 8>;
    for (var k = 0; k < 8; k++) {
        packed[k] = pack2x16float(vec2f(out[2 * k], out[2 * k + 1]));
    }
    first[at] = packed;
}

@compute @workgroup_size(8, 8)
fn layer2(@builtin(global_invocation_id) id: vec3u) {
    if (id.x >= frame.size.z || id.y >= frame.size.w) {
        return;
    }
    let w = base();
    let limit = vec2i(frame.size.zw) - 1;
    var spatial: array<f32, 16>;
    for (var dy = 0; dy < 3; dy++) {
        for (var dx = 0; dx < 3; dx++) {
            let q = clamp(vec2i(id.xy) + vec2i(dx - 1, dy - 1), vec2i(0), limit);
            let row = first_in[u32(q.y) * frame.size.z + u32(q.x)];
            let tap = u32(dy * 3 + dx);
            for (var c = 0u; c < 16u; c++) {
                spatial[c] += weights[w + DEPTHWISE + c * 9u + tap] * unpack2x16float(row[c / 2u])[c % 2u];
            }
        }
    }
    for (var c = 0u; c < 16u; c++) {
        spatial[c] = leaky(spatial[c] + weights[w + DEPTHWISE + 144u + c], 0.12);
    }
    var mixed: array<f32, 16>;
    for (var o = 0u; o < 16u; o++) {
        var sum = weights[w + MIX + 256u + o];
        for (var i = 0u; i < 16u; i++) {
            sum += weights[w + MIX + o * 16u + i] * spatial[i];
        }
        mixed[o] = leaky(sum, 0.12);
    }
    var taps: array<f32, 12>;
    for (var o = 0u; o < 12u; o++) {
        var sum = weights[w + LAST + 192u + o];
        for (var i = 0u; i < 16u; i++) {
            sum += weights[w + LAST + o * 16u + i] * mixed[i];
        }
        taps[o] = sum;
    }
    let peak = max(max(taps[0], taps[1]), max(taps[2], taps[3]));
    let at = id.y * frame.size.z + id.x;
    var colour = vec3f(0.0);
    var total = 0.0;
    for (var j = 0u; j < 4u; j++) {
        let p = exp(taps[j] - peak);
        total += p;
        colour += p * vec3f(feature(at, 3u * j), feature(at, 3u * j + 1u), feature(at, 3u * j + 2u));
    }
    colour /= total;
    var packed: array<u32, 6>;
    packed[0] = pack2x16float(colour.rg);
    packed[1] = pack2x16float(vec2f(colour.b, 0.28 * tanh(taps[4])));
    packed[2] = pack2x16float(vec2f(0.28 * tanh(taps[5]), 0.28 * tanh(taps[6])));
    packed[3] = pack2x16float(vec2f(0.28 * tanh(taps[7]), 0.28 * tanh(taps[8])));
    packed[4] = pack2x16float(vec2f(0.28 * tanh(taps[9]), 0.28 * tanh(taps[10])));
    packed[5] = pack2x16float(vec2f(0.28 * tanh(taps[11]), 0.0));
    mid[at] = packed;
}
