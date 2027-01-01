// 每帧把波谱合成四张可平铺的坡度图，连同各级缩小图。缩小图不是由大图平均来的，
// 而是直接少加短波，所以每一级丢掉多少起伏都有准数，见 voxel/water/waves.rs 的 `lost`。
const LAYERS = 4u;
const PER_LAYER = 64u;
const TURN = 6.2831853;

// 一列波：xy 一张图里有几个整周期，z 坡度幅度，w 这一刻的相位。
@group(0) @binding(0) var<storage, read> waves: array<vec4<f32>>;
@group(0) @binding(1) var sheet: texture_storage_2d_array<rgba16float, write>;

struct PreparedWave {
    cycles: vec2<f32>,
    phase: f32,
    height: f32,
    slope: vec2<f32>,
}

// 每层正好有 8×8 个线程，分摊与取样位置无关的幅度与方向计算。
var<workgroup> prepared: array<PreparedWave, LAYERS * PER_LAYER>;

@compute @workgroup_size(8, 8, 4)
fn sum_waves(@builtin(global_invocation_id) id: vec3<u32>, @builtin(local_invocation_index) lane: u32) {
    let size = textureDimensions(sheet).x;
    let w = waves[lane];
    let n = length(w.xy);
    // 与 voxel/water/waves.rs 的 kept 相同，按每一级图的大小滤去短波。
    let blur = 0.5 * TURN * n / f32(size);
    let amount = w.z * exp(-0.5 * blur * blur);
    prepared[lane] = PreparedWave(w.xy, w.w, amount / (TURN * n), w.xy / n * amount);
    workgroupBarrier();

    // 小于一个工作组的缩小图也需要完整的波形数据。
    if any(id.xy >= vec2(size)) { return; }
    let at = (vec2<f32>(id.xy) + 0.5) / f32(size);
    var slope = vec2(0.);
    var height = 0.;
    let first = id.z * PER_LAYER;
    for (var k = 0u; k < PER_LAYER; k++) {
        let w = prepared[first + k];
        let phase = TURN * fract(dot(w.cycles, at)) + w.phase;
        slope += w.slope * cos(phase);
        height += w.height * sin(phase);
    }
    // z 是高度，以一张图的边长为单位。
    textureStore(sheet, id.xy, id.z, vec4(slope, height, 0.));
}
