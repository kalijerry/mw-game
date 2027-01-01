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
    planes: vec4<f32>, // xy 近远裁剪面，z 倒影中真实视点高出多少（平时为 0），w 有间接光输入时为 1
}
@group(0) @binding(1) var<uniform> lens: Lens;

// 像素看到的点，相对相机。
fn from_eye(uv: vec2<f32>, depth: f32) -> vec3<f32> {
    return eye_ray(uv) * ahead_of(depth);
}

fn eye_ray(uv: vec2<f32>) -> vec3<f32> {
    return lens.corner.xyz + lens.right.xyz * uv.x + lens.down.xyz * uv.y;
}

// 深度换算成沿视线方向的格数。
fn ahead_of(depth: f32) -> f32 {
    return lens.planes.x * lens.planes.y / (lens.planes.y - depth * (lens.planes.y - lens.planes.x));
}

// 深度取 1：深度测试只放过画了东西的像素。
@vertex fn light_vs(@builtin(vertex_index) k: u32) -> @builtin(position) vec4<f32> {
    return vec4(vec2(f32((k << 1u) & 2u), f32(k & 2u)) * 2. - 1., 1., 1.);
}

// 远处的湿地至少有多粗。
const FAR_WET_ROUGH = 0.7;
// 湿草坪逆光那条亮带有多亮。
const DEW_SHINE = 2.2;
// 叶尖上的水膜映出的那道白光有多亮，以及水膜起伏的坡度。
const DEW_GLEAM = 14.;
const DEW_ROLL = 0.2;
const GLEAM_MOST = 2.6;
// 阴沉沉的白天，露天处的灯显得亮出这么多倍：眼睛适应了四周的暗，按真实比例画灯像没点着。
const LAMP_IN_GLOOM = 6.;
// 晨霭里背阴处的光乘上它：偏冷，雾气四面散来的光也让暗处更亮。
const SHADE_BLUE = vec3(1.55, 1.72, 2.25);
// 阴天逆光的草叶，直射光另乘它。
const REED_RIM = vec3(0.19, 0.40, 0.42);
// 太阳贴近地平线时光平着穿过草丛，绿边再亮几倍。
const REED_LOW = 2.2;
// 晨霭把远处草丛的明暗抹平，晒着的草尖先亮出这么多。
const DAWN_TIPS = 0.5;
// 晨霭里直射光另乘的金色。
const DAWN_GOLD = vec3(1.55, 1.36, 0.98);
// 云洞照亮草坡时，草地把这几成日光反到旁边竖着的面上，带着泥和草的暖色。
const SLOPE_BOUNCE = vec3(0.105, 0.095, 0.060);
// 看面前这么多格处晒不晒得到太阳，要躲开这个面自己的影子。
const SLOPE_AHEAD = 1.5;
// 天边烧红时四面都是红霞，背阴处的光乘上它。
const RUDDY_SHADE = vec3(2.0, 1.7, 1.5);
const NIGHT_LEAF = vec3(0.34, 0.42, 0.50); // 月光下草叶的颜色和亮度
const MOON_GLOSS = 0.12; // 月光在干石头上的反光最多加这么亮
// 金色的傍晚，背着太阳的地方乘上它：四面的霞光把暗处托起来一些，看得见细节，也不另外染黄。
const GOLD_SHADE = vec3(1.35, 1.25, 1.32);
// 太阳低又全阴时，草坪的底色乘上它。
const LAWN_LIFT = vec3(0.9, 1.5, 1.3);

// 太阳低又全阴时光是一片灰黄，透光的草叶看着也发灰；不透光的草坪反过来补一点绿。太阳高的雨天仍是鲜绿。
fn dulled(c: vec3<f32>, thin: f32, up: f32) -> vec3<f32> {
    let weather = day.cloud.w * (1. - smoothstep(0.36, 0.58, g.sun.y));
    if weather == 0. { return c; }
    let low = weather * greenness(c);
    // 草坪没有透光的亮尖，全靠底色显绿，不补就被灰黄的光染成泥。
    // 只补顶面：草方块的侧面常挨着灯，补了就比上面的草艳一截。侧面不透光，压到草叶的三分之一，再多就成了泥。
    if thin <= 0. && up > 0.5 { return c * mix(vec3(1.), LAWN_LIFT, low); }
    return mix(c, dot(c, vec3(0.2126, 0.7152, 0.0722)) * vec3(1.05, 0.99, 0.85), select(0.2, 0.6, thin > 0.) * low);
}

// 月光下眼睛几乎分不出颜色：透过草叶的月光不再是白天的鲜绿，也不比旁边的地面亮。返回要乘上的倍数。
fn moonlit(c: vec3<f32>) -> vec3<f32> {
    return NIGHT_LEAF * bright_of(c) / max(c, vec3(1e-6));
}

// 草坪和苔藓的面是无数竖着的细叶，湿了也一样：低着看不会像石板那样映出一片天。积水除外。
fn turfy(s: Skin) -> f32 {
    if s.thin > 0. || s.rough <= 0.45 || s.metal >= 1. { return 0.; }
    return greenness(s.albedo) * smoothstep(0.45, 0.65, s.rough) * (1. - s.metal);
}

// 湿草坪逆着低太阳看，光穿过挂水的叶尖，整片发亮，被草影一道道切断；太阳高、夜间或顺着光时看不见。
fn dewy(v: vec3<f32>) -> f32 {
    let sun_share = select(1., clamp(day.haze.w, 0., 1.), layered_rain());
    if sun_share <= 0. { return 0.; }
    let facing = max(-dot(v.xz, g.sun.xz), 0.);
    return DEW_SHINE * facing * facing * (1. - smoothstep(0.3, 0.5, g.sun.y)) * sun_share;
}

// 同一条亮带的正中间：叶尖上连成片的水膜像起伏很小的水面，低太阳在正前方映出一条又窄又长的白光。
// 起伏用 `DEW_ROLL` 的坡度算，两侧几度就暗下去。低头看脚下时视线穿进草叶之间，水膜被挡住，光只留在远处。`n` 是水膜大处的朝向。
fn gleaming(v: vec3<f32>, n: vec3<f32>) -> f32 {
    let h = normalize(v + g.sun.xyz);
    let up = max(dot(h, n), 1e-3);
    let spread = DEW_ROLL * DEW_ROLL;
    let tilt = (1. - up * up) / (up * up);
    let bent = pow(1. - max(dot(v, h), 0.), 5.);
    let lobe = exp(-tilt / spread) / (3.14159 * spread * up * up * up * up);
    let skim = pow(1. - abs(v.y), 5.);
    let gleam = DEW_GLEAM * skim * lobe * (0.02 + 0.98 * bent) * 0.25 / max(v.y, 0.12);
    // 远处贴着地面看，算出来的比近处强十几倍，会冲成一片死白，慢慢压到上限。
    // 太阳再高一点，草叶之间互相挡着，连不成一整片水光，只剩一层暗暗的湿亮。水洼夹在草里，跟着一起暗。
    let low_sun = mix(0.1, 1., 1. - smoothstep(0.21, 0.35, g.sun.y)) * (1. - smoothstep(0.3, 0.5, g.sun.y));
    return gleam / (1. + gleam / GLEAM_MOST) * low_sun;
}

// 相对相机的一点上水膜厚不厚：草根低的地方存得住水，反光连成片；高出来的地方只挂着水珠，亮带在那里断开。
fn filmed(at: vec3<f32>) -> f32 {
    // 此时 gleaming 的低太阳权重已经为零，省下两次三维噪声。
    if g.sun.y >= 0.5 { return 1.; }
    let sun_share = select(1., clamp(day.haze.w, 0., 1.), layered_rain());
    // 夜间不再给湿草坪叠暖色低太阳反光，同时省下两次三维噪声。
    if sun_share <= 0. { return 0.; }
    let eye = floor(g.eye_time.xyz);
    let base = vec3<i32>(eye) + vec3(g.origin.x, 0, g.origin.z) * 4096;
    let local = at + (g.eye_time.xyz - eye);
    let low = puff(base, local, 1, 2) * 0.6 + puff(base, local, 5, 4) * 0.4;
    return mix(0.12, 1.6, smoothstep(0.42, 0.58, low)) * sun_share;
}

// 云洞照亮的草坡反到竖着的面 `p` 上的光。只有面前的地真的晒着太阳才有：屋里、载具里、树荫下没有；
// 高到云里，脚下也没有地面能反光。
fn slope_bounce(p: vec3<f32>, face: vec3<f32>, sky: f32) -> vec3<f32> {
    let part = day.cloud.w * (1. - under_clouds()) * sky * sky * (1. - abs(face.y))
        * (1. - smoothstep(CLOUD_LOW - 80., CLOUD_LOW - 20., p.y));
    if part <= 0.01 { return vec3(0.); }
    return day.main_light.rgb * ground_shade(p) * SLOPE_BOUNCE * (part * air_unshaded(p + face * SLOPE_AHEAD));
}

@fragment fn light_fs(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    sun_pixel = at.xy;
    let p = vec2<i32>(at.xy);
    let uv = at.xy / vec2<f32>(textureDimensions(depth_map));
    let depth = textureLoad(depth_map, p, 0);
    let ahead = ahead_of(depth);
    let to = eye_ray(uv) * ahead;
    let shape = textureLoad(shape_map, p, 0);
    let lit = textureLoad(light_map, p, 0);
    let mat = textureLoad(material_map, p, 0);
    let shown = textureLoad(albedo_map, p, 0);
    var code = u32(shown.a * 255. + 0.5);
    let n = unfold(shape.xy);
    let v = -normalize(to);
    var brush = vec4(0.);
    var metal = mat.y;
    if BRUSHED_LIGHT && (code == BRUSH_FACE || code == BRUSH_TURNED) {
        code = select(lamp_face(n), TURNED, code == BRUSH_TURNED);
        metal = 1.;
        let fade = 1. - smoothstep(RELIEF_NEAR, RELIEF_FAR, length(to));
        // 极光滑时保住太阳的最小尺寸；缩小后粗糙度升高、或水膜盖住细纹时渐退。
        let polish = smoothstep(LEAST_ROUGH, 0.16, mat.x) * (1. - smoothstep(0.32, 0.48, mat.x));
        // 贴着面看时许多条纹挤到一个像素里，移动时收回窄轴，避免亮边跳动。
        let visible = smoothstep(0.2, 0.55, dot(n, v)) * (1. - smoothstep(0., 0.5, mat.w));
        brush = unpack_brush(mat.y, n, fade * polish * visible);
    }
    let kind = select(0u, code - SOAKED, code > SOAKED && code < LOFTY);
    let face = select(normal_of(select(code, 2u, kind > 0u)), n, code >= LOFTY);
    if PATH_REUSE && tracing.stable_reflection > 0. { path_receiver(to, face, n, code, mat); }
    if HIT_REUSE { hit_receiver(to, shape.xy, mat, shown); }
    let world = to + g.eye_time.xyz;

    var skin = Skin(albedo(shown.rgb), n, mat.x, metal, lit.w, brush);
    let standing = turf_pool(kind, to, lit.x);
    if standing.depth > 0. { skin.n = normalize(mix(skin.n, standing.n, smoothstep(0.1, 0.5, standing.depth))); }
    let pool = max(clamp(mat.w * 2. - 1., 0., 1.), standing.depth);
    let sward = turfy(skin);
    let turf = sward * (1. - pool);
    if mat.w > 0. { skin = soaked(skin, max(min(mat.w * 2., 1.), pool), pool); }
    skin.rough = mix(skin.rough, 1., turf);
    // 远处湿台阶的顶面窄得不到一个像素，照旧映出太阳就成了雾里一条条亮线。
    if mat.w > 0. { skin.rough = max(skin.rough, FAR_WET_ROUGH * smoothstep(60., 160., length(to)) * (1. - skin.metal)); }
    skin.albedo = dulled(skin.albedo, skin.thin, face.y);
    // 云洞里的草坡被漫开的光照成一片，不是一片片草叶各亮各的。
    if lit.w > 0. { skin.n = normalize(skin.n + vec3(0., 1.6 * day.cloud.w * (1. - under_clouds()), 0.)); }
    var traced = vec4(0.);
    // 附加通道也能提供有效的 1×1 贴图。超过渐隐距离后四个采样点的权重都为零。
    if lens.planes.w > 0. && ahead < INDIRECT_REACH { traced = indirect_light(at.xy, ahead); }
    var from_sky = vec3(0.);
    // 封闭处也能收到光追的反弹光，不能只看格子的天光。
    if lit.x > 0. || traced.a > 0. {
        let sky = sky_on(skin.n);
        if lit.x > 0. && traced.a < 1. {
            var untraced = sky;
            // 竖直面的一部分天光换成晒着的地面反上来的暖光。
            if GROUND_GLOW > 0. {
                let up = max(face.y, 0.);
                untraced = sky * mix(0.5, 1., up) + day.main_light.rgb * EARTH * (max(g.sun.y, 0.) * GROUND_GLOW * (0.65 - 0.35 * face.y));
            }
            from_sky = untraced * lit.x * lit.x * (1. - traced.a);
        }
        if traced.a > 0. {
            let tilt = clamp(bright_of(sky) / max(bright_of(sky_on(face)), 1e-4), 0.5, 1.5);
            from_sky += traced.rgb * tilt;
        }
    }
    // 顶点带来的遮蔽只有四级、只管一格；光追算过大处以后它只留一半，近处交给逐像素的。
    var ao = mix(shape.z, sqrt(shape.z), traced.a);
    // 接触遮蔽只会取较暗的一项，到下限后再采样也不会变暗。
    if lit.w <= 0. && ao > CONTACT_LEAST { ao = min(ao, contact(to, v, face, ahead, at.xy)); }
    let canopy = canopied(skin);
    if canopy > 0. { ao = mix(ao, max(ao, CANOPY_LEAST) * clumped(to), canopy); }
    let lamps = near_lamps(skin, v, to, face, lit.y, at.xy);
    var crown = 1.;
    var canopy_leak = vec3(0.);
    if canopy > 0. {
        crown = mix(1., crowned(face, to), canopy);
        canopy_leak = max(leaked_in(skin.albedo, lit.x) - from_sky, vec3(0.)) * (canopy * ao * crown);
    }
    let lit_room = surrounding(skin.n, vec4(0., lit.yzw), ao) + from_sky * (ao * crown);
    // 晨霭里直射光是金的，背阴处只剩蓝天照着，偏冷；两边一冷一暖，影子才看得出来。
    let dawn = smoothstep(0.0010, 0.0035, day.haze.x) * day.haze.w * (1. - day.cloud.w) * (1. - day.haze.z) * smoothstep(0.2, 0.4, g.sun.y);
    let room = lit_room * mix(vec3(1.), SHADE_BLUE, dawn) * mix(vec3(1.), RUDDY_SHADE, burning()) * mix(vec3(1.), GOLD_SHADE, golden() * golden())
        + slope_bounce(world, face, lit.x) * ao
        + canopy_leak;
    let around = room - (lamp_light(lit.y) - lamps.rest) * ao;
    var mirror = vec3(0.);
    soaked_ground = min(mat.w * 2., 1.) * smoothstep(0.7, 1., face.y) * (1. - turf);
    if canopy < 1. { mirror = mirrored(skin, face, to, v, lit, ao, room); }
    if tracing.turn == 0. && mirrors() { mirror = quad_mean(mirror, vec4(skin.n, skin.rough), ahead, at.xy); }
    if PATH_REUSE && tracing.stable_reflection > 0. {
        // 在一致的控制流取导数。粗糙度和金属度组合落在 0 到 3，偏移 4 隔开完整采样的像素。
        let group = skin.rough + 2. * skin.metal + select(4., 0., path_single);
        let gather = quad_mean(mirror, vec4(skin.n, group), ahead, at.xy);
        let strength = smoothstep(0.17, 0.30, skin.rough) * 0.62;
        if path_single { mirror = mix(mirror, gather, strength); }
    }
    if HIT_REUSE && depth >= 1. { discard; }
    if standing.depth > 0. { mirror = among_reeds(mirror, skin, to, v, standing.reeds, room); }
    if g.horizon.w > 0. && (pool > 0. || soaked_ground > 0.) { mirror *= mix(1., cpl_reflect(max(dot(skin.n, v), 0.)), max(pool, soaked_ground)); }
    var c = material_ambient(skin, v, around, mirror, canopy) + cloth_film(kind, skin, v, mat.w) * ao;
    // 天光传不到的地方太阳也照不到，阴影图之外靠它挡住漏光。
    let sun = day.main_light.rgb * smoothstep(0.35, 0.95, lit.x) * mix(1., ao, select(0.25, 0.5, lit.w > 0.)) * shape.a;
    var visibility = 0.;
    var incident = vec4(g.sun.xyz, 0.);
    if sun.r + sun.b > 1e-5 && wet_on(WET_BEND) { incident = pool_sun(world, face); }
    if sun.r + sun.b > 1e-5 && (dot(face, incident.xyz) > 0. || lit.w > 0.) {
        let entry = world + incident.xyz * incident.w;
        visibility = sunlit(shadow_place(entry, face), entry);
    }
    // 保留半影里的原始权重。完全挡住的直射光不用再查云影、彩玻璃或算材质。
    if visibility > 0. {
        let beam = dusk_beam(sun) * visibility * beyond_shadows(to) * ground_shade(world) * sun_tint(world) * mix(vec3(1.), DAWN_GOLD, dawn);
        // 湿的侧面从水里往上看，斜斜映着太阳，白成一条，把灯窗的颜色都盖住了；倒影里除了金属都只留散开的光。
        // 再粗就会带上布料那样的绒毛光。
        var plain = skin;
        if lens.planes.z != 0. { plain.rough = max(plain.rough, 0.86 * (1. - skin.metal)); }
        var direct = material_direct(plain, v, incident.xyz, beam);
        // 夜里曝光高，干石头的月光反射有上限，积水和金属可以更亮。
        let dull = (1. - day.haze.w) * (1. - pool) * (1. - skin.metal);
        if dull > 0. { direct = mix(direct, min(direct, beam * (skin.albedo + MOON_GLOSS)), dull); }
        // 草皮积水的太阳亮带和湿草合算，先压住普通镜面反光。
        if standing.depth > 0. {
            let clear = smoothstep(0., 0.5, standing.depth);
            direct = mix(direct, min(direct, beam * skin.albedo / 3.14159), clear);
        }
        // 阴天薄水膜的高光有上限，积水和金属照旧。
        if soaked_ground > 0. {
            let mud = soaked_ground * (1. - pool) * (1. - skin.metal) * smoothstep(0.2, 0.6, day.cloud.w);
            direct = mix(direct, min(direct, beam * skin.albedo * 0.5), mud);
        }
        if lit.w > 0. {
            // 厚云下逆光的绿叶只镶一道绿边，其他颜色的花瓣照旧透亮。
            let grassy = smoothstep(0.85, 1., skin.albedo.g / max(max(skin.albedo.r, skin.albedo.b * 1.4), 1e-3));
            let thin = smoothstep(0., 0.2, lit.w);
            let low = under_clouds();
            let hazy = day.cloud.w * low * grassy * thin;
            direct = direct * mix(vec3(1.), REED_RIM * mix(1., REED_LOW, low * low), hazy)
                * (1. + DAWN_TIPS * dawn * thin)
                * mix(vec3(1.), moonlit(direct), (1. - day.haze.w) * greenness(skin.albedo) * thin);
        }
        c += direct;
        let dew = sward * (1. - pool + standing.depth) * min(mat.w * 2., 1.) * max(face.y, 0.);
        if dew > 0. && g.sun.y < 0.5 {
            // 水珠映的是云缝里那片天，反光比直射光白。贴图上的暗处只少挂一点水。
            let tips = 0.86 + 0.24 * smoothstep(0.03, 0.13, bright_of(skin.albedo));
            let glint = bright_of(beam) * vec3(1.22, 1., 0.62) * (gleaming(v, vec3(0., 1., 0.)) * mix(tips * filmed(to), POOL_GLEAM, standing.depth));
            c += (beam * skin.albedo * (dewy(v) / 3.14159) * (1. - pool) + glint) * dew;
        }
    }
    let gloom = 1. + LAMP_IN_GLOOM * day.cloud.w * lit.x * day.sun_light.w;
    c += lamps.light * ao * gloom;
    if wet_on(WET_POOLS) { c += skin.albedo * ao * puddle_bounce(world, face, length(to)); }
    if near.area.w > 0. {
        c += local_lights(skin, v, to, face) * ao;
    }
    c += skin.albedo * held_light(world, skin.n, lit.y) * ao;
    // 这一项不跟着提亮：灯自己的框架紧挨着光源，提亮了会和灯窗糊成一片。
    c += lamps.rest * ao * skin_f0(skin) * mat.z * mat.z * LAMP_SHINE;
    c += skin.albedo * shining(lit.z) * sqrt(gloom);
    return vec4(into_sky(c, to / select(1., LOFTY_CLEAR, code == LOFTY)), 1. - mirror_wary);
}
