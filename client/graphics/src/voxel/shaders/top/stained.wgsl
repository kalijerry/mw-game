// 阳光穿过玻璃和冰以后剩下几成、什么颜色。图从太阳方向画，和近处阴影图同一个投影，见 voxel/stained.rs。
// 每块只在朝着太阳的那一面乘一次，不管多厚：和看过去时一格玻璃的颜色一致。
// 打光那一步的贴图已经到 16 张的上限，画好后抄进缓冲来读。每个像素两个数，四个半精度：留下几成（红绿蓝）和最近那块的深度。
@group(2) @binding(2) var<storage, read> stained_map: array<vec2<u32>>;
const STAIN_EDGE = 1024;

const GLASS_STAIN = 0.82; // 一格厚的玻璃，与 clear_glass.wgsl 的 GLASS_LEAST、GLASS_DEEP 对应
const ICE_STAIN = 1.5;
const STAIN_GAP = 0.0015; // 深度差在三分之一格上下算同一块，玻璃不给自己的边框染色

struct Stain {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) tile: u32,
}

@vertex fn stained_vs(i: In, @builtin(instance_index) inst: u32) -> Stain {
    let s = sheet_from_sun(i, inst);
    return Stain(s.clip, s.uv, s.tile);
}

@fragment fn stained_fs(i: Stain) -> @location(0) vec4<f32> {
    let medium = medium_of(i.tile);
    if medium == 0u { discard; }
    let glass = is_glass(i.tile);
    // 边框投的是实影，在阴影图里。
    if glass && is_frame(i.uv, i.tile) { discard; }
    let m = media.items[medium];
    // 冰里散开的光大半还是往下走，只算丢掉三成。
    let lost = select((m.rgb + 0.3 * m.w) * ICE_STAIN, m.rgb * GLASS_STAIN, glass);
    return vec4(exp(-lost), i.clip.z);
}

fn stain_at(p: vec2<i32>, depth: f32) -> vec3<f32> {
    let q = clamp(p, vec2(0), vec2(STAIN_EDGE - 1));
    let s = stained_map[q.y * STAIN_EDGE + q.x];
    let more = unpack2x16float(s.y);
    return select(vec3(1.), vec3(unpack2x16float(s.x), more.x), depth > more.y + STAIN_GAP);
}

// 照到 `world` 的阳光被染成什么颜色。四个像素各自比过深度再混，玻璃前面的东西不会沾上颜色。
fn sun_tint(world: vec3<f32>) -> vec3<f32> {
    // 附近没有玻璃时绑的是一小段空缓冲。
    if arrayLength(&stained_map) < 2u || g.shadow.x < 0.5 { return vec3(1.); }
    let l = g.light_vp * vec4(world, 1.);
    if any(abs(l.xy) >= vec2(1.)) { return vec3(1.); }
    let at = vec2(l.x * 0.5 + 0.5, 0.5 - l.y * 0.5) * f32(STAIN_EDGE) - 0.5;
    let p = vec2<i32>(floor(at));
    let f = fract(at);
    let a = stain_at(p, l.z);
    let b = stain_at(p + vec2(1, 0), l.z);
    let c = stain_at(p + vec2(0, 1), l.z);
    let d = stain_at(p + vec2(1, 1), l.z);
    let tint = mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
    // 图的边上淡出，接到没有颜色的远处。
    return mix(tint, vec3(1.), smoothstep(0.85, 1., max(abs(l.x), abs(l.y))));
}
