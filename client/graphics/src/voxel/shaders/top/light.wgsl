// 最高档第二步：按几何贴图给每个像素打一次光，写线性亮度。
@group(1) @binding(0) var albedo_map: texture_2d<f32>;
@group(1) @binding(1) var shape_map: texture_2d<f32>;
@group(1) @binding(2) var light_map: texture_2d<f32>;
@group(1) @binding(3) var material_map: texture_2d<f32>;
@group(1) @binding(4) var depth_map: texture_depth_2d;

// 从相机出发、不带世界坐标的镜头参数：离世界原点很远时也不丢精度。
struct Lens {
    corner: vec4<f32>, // 画面左上角方向，沿视线前进一格时的位移
    right: vec4<f32>,  // 横穿整幅画面的位移
    down: vec4<f32>,
    planes: vec4<f32>, // x 近裁剪面，y 远裁剪面
}
@group(0) @binding(1) var<uniform> lens: Lens;

// 像素看到的点，相对相机。
fn from_eye(uv: vec2<f32>, depth: f32) -> vec3<f32> {
    let ahead = lens.planes.x * lens.planes.y / (lens.planes.y - depth * (lens.planes.y - lens.planes.x));
    return (lens.corner.xyz + lens.right.xyz * uv.x + lens.down.xyz * uv.y) * ahead;
}

// 朝上的面天光最足，与各面固定的比例（SKY_SIDE）在正方向上一致，中间平滑过渡。
fn sky_side(n: vec3<f32>) -> f32 {
    let w = n * n;
    return w.x * 0.72 + w.y * select(0.42, 1., n.y > 0.) + w.z * 0.60;
}

// 深度取 1：深度测试只放过画了东西的像素。
@vertex fn light_vs(@builtin(vertex_index) k: u32) -> @builtin(position) vec4<f32> {
    return vec4(vec2(f32((k << 1u) & 2u), f32(k & 2u)) * 2. - 1., 1., 1.);
}

@fragment fn light_fs(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let p = vec2<i32>(at.xy);
    let uv = at.xy / vec2<f32>(textureDimensions(depth_map));
    let to = from_eye(uv, textureLoad(depth_map, p, 0));
    let world = to + g.eye_time.xyz;
    let albedo = textureLoad(albedo_map, p, 0);
    let shape = textureLoad(shape_map, p, 0);
    let n = unfold(shape.xy);
    let lit = textureLoad(light_map, p, 0);
    let mat = textureLoad(material_map, p, 0);
    let face = NORMALS[min(u32(albedo.a * 255. + 0.5), 5u)];
    let ao = shape.z * mat.z;
    let v = -normalize(to);

    var skin = Skin(to_linear(albedo.rgb), n, mat.x, mat.y, lit.w);
    if mat.w > 0. {
        skin = soaked(skin, min(mat.w * 2., 1.), clamp(mat.w * 2. - 1., 0., 1.));
    }
    let around = ambient_light(sky_side(skin.n), lit.x, lit.y, ao);
    // 镜面朝向的天空；看不到天的地方按受光压暗。粗糙的面看到的是周围的平均。
    let r = reflect(-v, skin.n);
    let up = normalize(vec3(r.x, max(r.y, 0.02), r.z));
    let open_sky = lit.x * lit.x * ao * smoothstep(-0.35, 0.15, r.y);
    let sharp = to_linear(sky_glow(up)) * 1.35;
    let mirror = mix(mix(sharp, around, smoothstep(0.2, 0.9, skin.rough)) * 1., around, 1. - open_sky);
    var c = material_ambient(skin, v, around, mirror);
    let sun = direct_sun(1., lit.x) * mix(1., ao, 0.35) * shape.a;
    if sun.r > 0. && (dot(face, g.sun.xyz) > 0. || lit.w > 0.) {
        c += material_direct(skin, v, g.sun.xyz, sun * sunlit(shadow_place(world, face), world));
    }
    let glow = lit.z * lit.z * 64.;
    c += skin.albedo * glow;
    return vec4(encode(haze(tone(c), to)).rgb, 1.);
}
