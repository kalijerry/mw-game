// 画面分成一格格，记下每格里最近的东西有多远，存进 `marks` 的后几级。冰和玻璃找倒影时整段跳过空处用。
// 怎么用见 clear_echo.wgsl，次序见 voxel/clear/nearest.rs。
@group(0) @binding(0) var depths: texture_depth_2d;
@group(0) @binding(1) var finer: texture_2d<f32>;
// 与 light.wgsl 的 Lens 相同，只用到 planes。
struct Lens {
    corner: vec4<f32>,
    right: vec4<f32>,
    down: vec4<f32>,
    planes: vec4<f32>,
}
@group(0) @binding(2) var<uniform> lens: Lens;

// 半精度浮点数装得下的最远。
const MOST = 60000.;
// 半精度存下来会差万分之五，往近处收一点，宁可少跳也不漏。
const SAFE = 0.998;

@vertex fn nearest_vs(@builtin(vertex_index) k: u32) -> @builtin(position) vec4<f32> {
    return vec4(vec2(f32((k << 1u) & 2u), f32(k & 2u)) * 2. - 1., 0., 1.);
}

// 这一级的第 `p` 个像素盖住上一级的哪些，头尾都算。边长除不尽时多出来的也归到里面。
fn covered(p: vec2<i32>, small: vec2<i32>, large: vec2<i32>) -> vec4<i32> {
    return vec4(p * large / small, min(((p + 1) * large + small - 1) / small, large) - 1);
}

@fragment fn nearest_first_fs(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let large = vec2<i32>(textureDimensions(depths));
    let part = covered(vec2<i32>(at.xy), max(large >> vec2(3u), vec2(1)), large);
    var least = 1.;
    for (var y = part.y; y <= part.w; y++) {
        for (var x = part.x; x <= part.z; x++) { least = min(least, textureLoad(depths, vec2(x, y), 0)); }
    }
    // 深度和远近同向，最浅的就是最近的。
    let ahead = lens.planes.x * lens.planes.y / (lens.planes.y - least * (lens.planes.y - lens.planes.x));
    return vec4(min(ahead, MOST) * SAFE, 0., 0., 0.);
}

@fragment fn nearest_next_fs(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let large = vec2<i32>(textureDimensions(finer));
    let part = covered(vec2<i32>(at.xy), max(large >> vec2(1u), vec2(1)), large);
    var least = MOST;
    for (var y = part.y; y <= part.w; y++) {
        for (var x = part.x; x <= part.z; x++) { least = min(least, textureLoad(finer, vec2(x, y), 0).x); }
    }
    return vec4(least, 0., 0., 0.);
}
