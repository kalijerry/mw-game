// 最高档的倒影：表面朝反射方向看见什么。先在画面里找，找不到再取天空和地面。
// 读几何贴图和镜头参数，绑定写在 light.wgsl。

const SEEK_STEPS = 36;
const SEEK_FAR = 48.;     // 最远找多少格
const SEEK_ROUGH = 0.34;  // 比这更粗糙的面倒影糊成一片，不必在画面里找
const EARTH = vec3(0.13, 0.12, 0.085); // 没画出来的地面，按草地和泥土的平均颜色算

// 相对相机的一点落在画面哪里；z 是沿视线走了几格。
fn on_screen(p: vec3<f32>) -> vec3<f32> {
    // 抖动过的相机，画面中心方向不垂直于画面，要用画面的法线。
    let out = cross(lens.right.xyz, lens.down.xyz);
    let ahead = dot(p, out) / dot(lens.corner.xyz, out);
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
fn seek(from_here: vec3<f32>, dir: vec3<f32>) -> vec4<f32> {
    var low = 0.;
    var high = 0.;
    var in_front = true; // 上一步还在东西前面
    for (var k = 0; k < SEEK_STEPS; k++) {
        // 越远步子越大。
        let part = (f32(k) + 0.7) / f32(SEEK_STEPS);
        high = 0.06 + SEEK_FAR * part * part;
        let s = on_screen(from_here + dir * high);
        if s.z < lens.planes.x || any(s.xy <= vec2(0.)) || any(s.xy >= vec2(1.)) { return vec4(0.); }
        let behind = s.z > depth_at(s.xy);
        if behind && in_front {
            var near = low;
            var far = high;
            for (var j = 0; j < 6; j++) {
                let half = (near + far) * 0.5;
                let q = on_screen(from_here + dir * half);
                if q.z > depth_at(q.xy) { far = half; } else { near = half; }
            }
            let hit = on_screen(from_here + dir * far);
            // 还差得远，说明是从它背后经过，接着找。
            let past = hit.z - depth_at(hit.xy);
            let thick = 0.12 + (far - near) * 2. + hit.z * 0.006;
            if past < thick {
                let edge = min(min(hit.x, 1. - hit.x), min(hit.y, 1. - hit.y));
                let end = 1. - smoothstep(0.7, 1., far / SEEK_FAR);
                return vec4(lit_at(hit.xy), smoothstep(0., 0.08, edge) * end);
            }
        }
        in_front = !behind;
        low = high;
    }
    return vec4(0.);
}

// 天空和地面在反射方向上的样子。越粗糙，地平线越模糊，颜色越接近那一侧的平均。
fn outside(dir: vec3<f32>, rough: f32) -> vec3<f32> {
    let alpha = rough * rough;
    let above = vec3(dir.x, max(dir.y, 0.015), dir.z);
    let open = mix(sky_toward(normalize(above)), sky_on(dir), smoothstep(0.15, 0.85, rough));
    // 天上总有三成左右的云，不把它算进去，金属会映成一整片蓝。
    let cloud = day.cloud.rgb * 0.45 + sky_on(vec3(0., 1., 0.)) * 0.4;
    let sky = mix(open, cloud, 0.3 * (1. - day.cloud.w) * smoothstep(0.1, 0.16, rough));
    let floor_light = sky_on(vec3(0., 1., 0.)) + day.main_light.rgb * max(g.sun.y, 0.);
    let wide = 0.015 + alpha * 0.9;
    return mix(EARTH * floor_light, sky, smoothstep(-wide, wide, dir.y));
}

// `around` 是照到面上的天光与灯光；看不到天的地方，倒影就按它的亮度算。
fn mirrored(s: Skin, to: vec3<f32>, v: vec3<f32>, lit: vec4<f32>, ao: f32, around: vec3<f32>) -> vec3<f32> {
    let r = reflect(-v, s.n);
    // 水面映得出云，其他面映天空的底色就够。
    var far = outside(r, s.rough);
    if s.rough < 0.16 && r.y > 0.02 {
        far = mix(reflected_clouds(to + g.eye_time.xyz, r, far), far, smoothstep(0.1, 0.16, s.rough));
    }
    // 屋里四周不是白墙，映出来比照在面上的光暗。
    var seen = mix(around * 0.5, far, lit.x * lit.x * ao);
    let sure = 1. - smoothstep(SEEK_ROUGH * 0.6, SEEK_ROUGH, s.rough);
    if sure > 0. {
        let hit = seek(to + s.n * (0.01 + length(to) * 0.003), r);
        seen = mix(seen, hit.rgb, hit.a * sure);
    }
    return seen;
}
