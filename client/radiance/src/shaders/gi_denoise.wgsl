// 一组覆盖 8×8 个像素，一圈共享边缘多取 36 个点，避免九次独立查找稀疏探针。
// 共用两张受光贴图，空间滤波和历史裁剪在一次派发内完成。
struct TilePoint {
    at: vec3<f32>,
    valid: u32,
    normal: vec3<f32>,
    frames: f32,
    color: vec3<f32>,
}
var<workgroup> tile: array<TilePoint, 100>;

// 内置不透明几何的颜色贴图在 alpha 记着六个轴向面，直接读，免去四次邻域深度还原。
// 异形面、积水和植被保持从深度判面的做法。
@group(0) @binding(20) var gi_material: texture_2d<f32>;
fn tile_surface(p: vec2<i32>) -> Surface {
    let z = depth_at(p);
    if z >= 1. { return Surface(false, vec3(0.), vec3(0.)); }
    let face = u32(textureLoad(gi_material, p, 0).a * 255. + 0.5);
    if face >= 6u { return surface(p); }
    let at = world_at(vec2<f32>(p) + 0.5, z);
    return Surface(distance(at, u.eye.xyz) <= RANGE, at, axis(face));
}

fn read_point(q: vec2<i32>) -> TilePoint {
    let edge = vec2<i32>(textureDimensions(out)) - 1;
    let s = tile_surface(clamp(q, vec2(0), edge) * i32(u.limits.x));
    var p: TilePoint;
    if s.found {
        let found = gather(s);
        p.at = s.at;
        p.normal = s.normal;
        p.frames = found.frames;
        p.valid = select(1u, 2u, found.light.w > 0.);
        p.color = found.light.rgb / max(found.light.w, 1e-4);
    }
    return p;
}

@compute @workgroup_size(8, 8)
fn filtered(@builtin(global_invocation_id) id: vec3<u32>,
            @builtin(local_invocation_id) local: vec3<u32>,
            @builtin(local_invocation_index) index: u32) {
    let corner = vec2<i32>(id.xy - local.xy) - 1;
    for (var t = index; t < 100u; t += 64u) {
        tile[t] = read_point(corner + vec2<i32>(i32(t % 10u), i32(t / 10u)));
    }
    workgroupBarrier();
    if any(id.xy >= textureDimensions(out)) { return; }
    let q = vec2<i32>(id.xy);
    let base = local.x + local.y * 10u;
    let center = tile[base + 11u];
    if center.valid == 0u {
        textureStore(out, q, vec4(0.));
        return;
    }
    var sum = vec4(0.);
    var squared = vec3(0.);
    var age = center.frames;
    for (var i = 0u; i < 9u; i++) {
        let x = i % 3u;
        let y = i / 3u;
        let tap = tile[base + x + y * 10u];
        let d = tap.at - center.at;
        // 法线是轴向的。拒绝不同朝向、不同平面和沿视线相隔过远的邻居。
        if tap.valid < 2u || any(tap.normal != center.normal)
            || abs(dot(d, center.normal)) > 0.06 || dot(d, d) > 0.64 { continue; }
        let weight = select(1., 2., x == 1u) * select(1., 2., y == 1u);
        sum += vec4(tap.color, 1.) * weight;
        squared += tap.color * tap.color * weight;
        age = min(age, tap.frames);
    }
    let old = before(center.at);
    let mean = sum.rgb / max(1., sum.a);
    var color = mean;
    if old.a > 0. && age > 1. {
        let variance = max(vec3(0.), squared / max(1., sum.a) - mean * mean);
        let spread = 1.5 * sqrt(variance) + 0.05 * mean + vec3(0.002);
        let history_color = old.rgb / old.a;
        let past = clamp(history_color, mean - spread, mean + spread);
        color = select(history_color, mix(mean, past, kept(age, KEEP)), sum.a > 0.);
    }
    let depth_along_view = (u.eye_proj * vec4(center.at - u.eye.xyz, 1.)).w;
    textureStore(out, q, vec4(color, depth_along_view));
}
