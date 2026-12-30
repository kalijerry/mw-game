// 第二遍：用第一遍的深度金字塔测每个区块；新看见的补画，并记下本帧结果。
struct Params { eye_proj: mat4x4<f32>, eye: vec4<f32>, size: vec2<f32>, count: u32, levels: u32, overhang: f32, pyramid_info: array<vec4<u32>, 16> }
struct Command { index_count: u32, instance_count: u32, first_index: u32, base_vertex: i32, slot: u32 }

@group(0) @binding(0) var<uniform> params: Params;
// 第一遍实际用的命令：实例数是它画没画。
@group(0) @binding(1) var<storage, read> drawn: array<Command>;
@group(0) @binding(2) var<storage, read_write> visible: array<atomic<u32>>;
@group(0) @binding(3) var<storage, read_write> out: array<Command>;
@group(0) @binding(4) var<storage, read> origins: array<vec4<f32>>;
@group(0) @binding(5) var<storage, read> pyramid: array<f32>;

// 只有整个包围盒都比盖住它的最远深度还远，才算看不见。拿不准一律算看得见。
fn seen(lo: vec3<f32>, hi: vec3<f32>) -> bool {
    var rect_lo = vec2<f32>(1.0, 1.0);
    var rect_hi = vec2<f32>(0.0, 0.0);
    var nearest = 1.0;
    for (var i = 0u; i < 8u; i++) {
        let pick = vec3<bool>((i & 1u) != 0u, (i & 2u) != 0u, (i & 4u) != 0u);
        let clip = params.eye_proj * vec4<f32>(select(lo, hi, pick) - params.eye.xyz, 1.0);
        // 有角在相机后面或贴着近裁剪面时投影不可靠。
        if (clip.w <= 0.1) {
            return true;
        }
        let ndc = clip.xyz / clip.w;
        let uv = vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
        rect_lo = min(rect_lo, uv);
        rect_hi = max(rect_hi, uv);
        nearest = min(nearest, ndc.z);
    }
    let edge = params.size - 1.0;
    // 四周多算一个像素，抵消光栅化与投影的舍入差。
    let a = vec2<u32>(clamp(floor(rect_lo * params.size) - 1.0, vec2<f32>(0.0), edge));
    let b = vec2<u32>(clamp(ceil(rect_hi * params.size) + 1.0, vec2<f32>(0.0), edge));
    // 跨度 d 在 [2^k, 2^(k+1))。右移 k 位后至多跨两格，若仍跨两格再移一位。
    // 第 0 层已覆盖 4×4 像素。以包含两端的格子为准，最多读取四个深度值。
    let d = b - a;
    var shift = max(2u, firstLeadingBit(max(1u, max(d.x, d.y))));
    let span = (b >> vec2<u32>(shift)) - (a >> vec2<u32>(shift));
    shift += u32(any(span > vec2<u32>(1u)));
    let at = params.pyramid_info[shift - 2u];
    let p = a >> vec2<u32>(shift);
    let q = b >> vec2<u32>(shift);
    var far = 0.0;
    for (var y = p.y; y <= q.y; y++) {
        for (var x = p.x; x <= q.x; x++) {
            far = max(far, pyramid[at.x + y * at.y + x]);
        }
    }
    return nearest <= far;
}

@compute @workgroup_size(64)
fn test(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if (i >= params.count) {
        return;
    }
    var command = drawn[i];
    let origin = origins[command.slot].xyz;
    let now = u32(seen(origin - params.overhang, origin + 16.0 + params.overhang));
    // 第一遍画过的不再画。一个区块可能有几条命令，按槽位记的标记会被同区块的其他命令
    // 先改掉，所以看命令自己画没画。
    command.instance_count = now & (1u - command.instance_count);
    atomicStore(&visible[command.slot], now);
    out[i] = command;
}
