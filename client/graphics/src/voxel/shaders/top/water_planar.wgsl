// 平面倒影：从主水面底下翻上来看的一张画面，画法见 voxel/water/planar.rs。
struct PlanarView {
    view_proj: mat4x4<f32>,
    rays: Lens,
    eye: vec4<f32>, // 倒过来的视点；w 是水面高度，没有这张时非常低
}
struct Planar {
    views: array<PlanarView, 2>,
    lively: array<vec4<f32>, 4>, // 几个高度的水面：x 高度，y 波纹是大海的几分之几
}
@group(2) @binding(7) var<uniform> planar: Planar;
@group(2) @binding(8) var planar_color_0: texture_2d<f32>;
@group(2) @binding(9) var planar_depth_0: texture_depth_2d;
@group(2) @binding(10) var planar_color_1: texture_2d<f32>;
@group(2) @binding(11) var planar_depth_1: texture_depth_2d;

// 没有东西挡着的反射光线当作在这么远处碰上。
const OPEN_SKY = 2000.;

// 画倒影用的几何：和 solid_fs 一样，只是去掉水面以下的部分。
@fragment fn planar_fs(i: Solid) -> Layers {
    let seen = solid_layers(i);
    let to = from_eye(i.clip.xy * vec2(lens.right.w, lens.down.w), i.clip.z);
    // 往水下多留一个半像素，远处的水边才不会漏出一线天；远处的深度也分不清这么小的高低。
    let lap = 1.5 * length(lens.down.xyz) * lens.down.w * ahead_of(i.clip.z);
    if g.eye_time.y + to.y < lens.corner.w - lap { discard; }
    return seen;
}

// 这处水面的波纹有多大：1 是大海，水塘小得多。
fn liveliness(height: f32) -> f32 {
    var size = 0.3;
    var near = 0.3;
    for (var k = 0; k < 4; k++) {
        let off = abs(height - planar.lively[k].x);
        if off < near {
            near = off;
            size = planar.lively[k].y;
        }
    }
    return size;
}

// 这处水面该看哪一张倒影，都不合适时为 -1。
// 贴着高处水岸的一圈会高出八分之一格，流水会低一点，也算。
fn on_planar(height: f32) -> i32 {
    let off = abs(vec2(planar.views[0].eye.w, planar.views[1].eye.w) - height);
    if min(off.x, off.y) > 0.15 { return -1; }
    return select(0, 1, off.y < off.x);
}

fn planar_uv(k: i32, p: vec3<f32>) -> vec3<f32> {
    let c = planar.views[k].view_proj * vec4(p, 1.);
    return vec3(vec2(c.x, -c.y) / max(c.w, 1e-3) * 0.5 + 0.5, c.w);
}

fn planar_depth_at(k: i32, uv: vec2<f32>) -> f32 {
    if k == 0 { return textureLoad(planar_depth_0, vec2<i32>(uv * vec2<f32>(textureDimensions(planar_depth_0))), 0); }
    return textureLoad(planar_depth_1, vec2<i32>(uv * vec2<f32>(textureDimensions(planar_depth_1))), 0);
}

// 沿 `dir` 离开 `start` 的光线大约走多远碰上东西。`guess` 是先猜的距离。
fn planar_reach(k: i32, start: vec3<f32>, dir: vec3<f32>, guess: f32) -> f32 {
    let uv = clamp(planar_uv(k, start + dir * guess).xy, vec2(0.), vec2(0.9999));
    let depth = planar_depth_at(k, uv);
    if depth >= 1. { return OPEN_SKY; }
    let r = planar.views[k].rays;
    let ahead = r.planes.x * r.planes.y / (r.planes.y - depth * (r.planes.y - r.planes.x));
    let hit = planar.views[k].eye.xyz + (r.corner.xyz + r.right.xyz * uv.x + r.down.xyz * uv.y) * ahead;
    return max(dot(hit - start, dir), 0.);
}

struct Mirrored {
    color: vec4<f32>, // 已乘不透明度；a 为 0 的地方没有东西
    inside: f32,      // 0 表示落在这张画面外，不知道有没有
}

// 沿 `dir` 看到的倒影。
fn planar_seen(k: i32, start: vec3<f32>, dir: vec3<f32>, guess: f32) -> Mirrored {
    let at = planar_uv(k, start + dir * planar_reach(k, start, dir, guess));
    if at.z <= 0. { return Mirrored(vec4(0.), 0.); }
    let edge = min(at.xy, 1. - at.xy);
    let inside = smoothstep(0., 0.02, edge.x) * smoothstep(0., 0.02, edge.y);
    var c: vec4<f32>;
    if k == 0 { c = textureSampleLevel(planar_color_0, panorama_sampler, at.xy, 0.); }
    else { c = textureSampleLevel(planar_color_1, panorama_sampler, at.xy, 0.); }
    return Mirrored(c * inside, inside);
}
