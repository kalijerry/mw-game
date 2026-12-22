// 最高档的倒影：表面朝反射方向看见什么。先在画面里找，找不到再取天空和地面。
// 读几何贴图和镜头参数，绑定写在 light.wgsl。

const SEEK_STEPS = 28;
const SEEK_FAR = 48.;     // 最远找多少格
const SEEK_ROUGH = 0.34;  // 比这更粗糙的面倒影糊成一片，不必在画面里找
const EARTH = vec3(0.13, 0.12, 0.085); // 没画出来的地面，按草地和泥土的平均颜色算

// 相对相机的一点落在画面哪里；z 是沿视线走了几格。
fn on_screen(p: vec3<f32>) -> vec3<f32> {
    let ahead_dir = lens.corner.xyz + (lens.right.xyz + lens.down.xyz) * 0.5;
    let ahead = dot(p, ahead_dir) / dot(ahead_dir, ahead_dir);
    let q = p / max(ahead, 1e-4) - lens.corner.xyz;
    return vec3(dot(q, lens.right.xyz) / dot(lens.right.xyz, lens.right.xyz),
        dot(q, lens.down.xyz) / dot(lens.down.xyz, lens.down.xyz), ahead);
}

fn depth_at(uv: vec2<f32>) -> f32 {
    let size = vec2<f32>(textureDimensions(depth_map));
    let d = textureLoad(depth_map, vec2<i32>(uv * size), 0);
    return lens.planes.x * lens.planes.y / (lens.planes.y - d * (lens.planes.y - lens.planes.x));
}

// 画面里的一点照亮后有多亮。不再算它自己的倒影。
fn lit_at(uv: vec2<f32>) -> vec3<f32> {
    let p = vec2<i32>(uv * vec2<f32>(textureDimensions(depth_map)));
    let shape = textureLoad(shape_map, p, 0);
    let lit = textureLoad(light_map, p, 0);
    let world = from_eye(uv, textureLoad(depth_map, p, 0)) + g.eye_time.xyz;
    let c = albedo(textureLoad(albedo_map, p, 0).rgb);
    return c * (received(world, unfold(shape.xy), lit, shape.z) + shining(lit.z));
}

// 从 `from_here` 沿 `dir` 找画面里挡在路上的东西。a 是找到的把握，靠近画面边缘时变小。
fn seek(from_here: vec3<f32>, dir: vec3<f32>, jitter: f32) -> vec4<f32> {
    var low = 0.;
    var high = 0.;
    for (var k = 0; k < SEEK_STEPS; k++) {
        // 越远步子越大。
        let part = (f32(k) + jitter) / f32(SEEK_STEPS);
        high = 0.06 + SEEK_FAR * part * part;
        let s = on_screen(from_here + dir * high);
        if s.z < lens.planes.x || any(s.xy <= vec2(0.)) || any(s.xy >= vec2(1.)) { return vec4(0.); }
        let behind = s.z - depth_at(s.xy);
        if behind > 0. {
            // 从很厚的东西背后经过不算碰到。
            if behind > (high - low) * 1.5 + 0.3 { low = high; continue; }
            for (var j = 0; j < 5; j++) {
                let half = (low + high) * 0.5;
                let q = on_screen(from_here + dir * half);
                if q.z > depth_at(q.xy) { high = half; } else { low = half; }
            }
            let hit = on_screen(from_here + dir * high).xy;
            let edge = min(min(hit.x, 1. - hit.x), min(hit.y, 1. - hit.y));
            return vec4(lit_at(hit), smoothstep(0., 0.08, edge));
        }
        low = high;
    }
    return vec4(0.);
}

// 天空和地面在反射方向上的样子。越粗糙，地平线越模糊，颜色越接近那一侧的平均。
fn outside(dir: vec3<f32>, rough: f32) -> vec3<f32> {
    let alpha = rough * rough;
    let above = vec3(dir.x, max(dir.y, 0.015), dir.z);
    let sky = mix(sky_toward(normalize(above)), sky_on(dir), smoothstep(0.15, 0.85, rough));
    let floor_light = sky_on(vec3(0., 1., 0.)) + day.main_light.rgb * max(g.sun.y, 0.);
    let wide = 0.015 + alpha * 0.9;
    return mix(EARTH * floor_light, sky, smoothstep(-wide, wide, dir.y));
}

// `around` 是照到面上的天光与灯光；看不到天的地方，倒影就按它的亮度算。
fn mirrored(s: Skin, to: vec3<f32>, v: vec3<f32>, lit: vec4<f32>, ao: f32, around: vec3<f32>, at: vec2<f32>) -> vec3<f32> {
    let r = reflect(-v, s.n);
    // 水面映得出云，其他面映天空的底色就够。
    var far = outside(r, s.rough);
    if s.rough < 0.12 && r.y > 0.02 { far = reflected_clouds(to + g.eye_time.xyz, r, far); }
    var seen = mix(around, far, lit.x * lit.x * mix(ao, 1., 0.3));
    let sure = 1. - smoothstep(SEEK_ROUGH * 0.6, SEEK_ROUGH, s.rough);
    if sure > 0. {
        let jitter = 0.35 + 0.65 * cell_hash(vec2<i32>(at));
        let hit = seek(to + s.n * (0.01 + length(to) * 0.002), r, jitter);
        seen = mix(seen, hit.rgb, hit.a * sure);
    }
    return seen;
}
