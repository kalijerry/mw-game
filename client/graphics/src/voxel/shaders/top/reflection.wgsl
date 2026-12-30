// 最高档的倒影：表面朝反射方向看见什么。先在画面里找，找不到再取天空和地面。
// 读几何贴图和镜头参数，绑定写在 light.wgsl。

const SEEK_FAR = 48.;     // 最远找多少格
const GRAZE = 1.6;        // 从背后擦过时，相距不超过步长的几倍仍算映到了它
const SEEK_ROUGH = 0.42;  // 比这更粗糙的面倒影糊成一片，不必在画面里找
const SOAKED_SEEK = 0.75; // 湿透的地面放宽这么多：贴着地看它反光很强，映的是四周的草木，不找就按空旷的天空算，泥地白得像铺了沙
const BRUSHED = 0.18;     // 粗糙面的倒影散开多少。1 是按材质算足，那样几格外就认不出映的是什么
// 会动的模型在磨砂面上收紧散开程度，保留动作轮廓，同时避免和周围拉丝金属糊度差太远像贴纸。
const MOVER_SPREAD = 0.55;
// 墙没动，运动信息说历史可信，映像里的人却在动：映着人和人边上的像素只留最近两三帧，
// 不然挥动的胳膊会被抹掉、走过的地方留影子。数值按 upscale/own/resolve.wgsl 的 RIPPLE 那一档定。
const MIRROR_FRESH = 0.54;
// 这个像素对历史的不信任程度，记在打光结果的透明度里，由 motion.wgsl 写进反应遮罩。
var<private> mirror_wary: f32;
// 这个像素是朝上的湿地面到几成，草坪不算。由 light.wgsl 先填好。
var<private> soaked_ground: f32;
const MATTE = 0.35;       // 磨砂金属在画面里找的把握低于它就不找
const TILT = 0.2;         // 金属倒影里，贴图上的凹凸留下几成
const BLUNT = 0.4;        // 磨砂金属的倒影有几成按四周的平均亮度算
const FAINT = 0.002;      // 叶片的倒影占到几成亮度才值得在网格里找，两倍以上才算足
const EARTH = vec3(0.13, 0.12, 0.085); // 没画出来的地面，按草地和泥土的平均颜色算

// 朝向判断、会动的模型排除和打光共用同一个像素。位置用命中点的原始深度还原。
struct ReflectedPixel { p: vec2<i32>, to: vec3<f32>, lit: vec4<f32>, shape: vec4<f32> }
struct DepthTap { p: vec2<i32>, d: f32, s: f32 }

fn depth_tap(p: vec2<i32>) -> DepthTap {
    let d = textureLoad(depth_map, p, 0);
    return DepthTap(p, d, ahead_of(d));
}

fn reflected_pixel(uv: vec2<f32>, depth: f32, p: vec2<i32>) -> ReflectedPixel {
    let lit = textureLoad(light_map, p, 0);
    // 叶片不挑朝向，只有真正打光时才读它的法线和遮蔽。
    var shape = vec4(0.);
    if lit.w <= 0. { shape = textureLoad(shape_map, p, 0); }
    return ReflectedPixel(p, from_eye(uv, depth), lit, shape);
}

// 画面里的一点照亮后有多亮，从 `start`（相对相机）看过去。不再算它自己的倒影；发光上限与体素光追一致，灯移出画面时不跳亮。
fn lit_at(pixel: ReflectedPixel, start: vec3<f32>, uv_depth: vec3<f32>, cached: bool) -> vec3<f32> {
    let p = pixel.p;
    let raw = textureLoad(albedo_map, p, 0).rgb;
    if all(raw == vec3(0.)) { return vec3(0.); }
    // 湿地覆盖留下的候选没做过朝向检查，底色非黑时才补读表面。
    var surface = pixel;
    if !cached { surface = reflected_pixel(uv_depth.xy, uv_depth.z, p); }
    let lit = surface.lit;
    var shape = surface.shape;
    if lit.w > 0. { shape = textureLoad(shape_map, p, 0); }
    let to = surface.to;
    let world = to + g.eye_time.xyz;
    let c = albedo(raw);
    let n = unfold(shape.xy);
    // 树冠和直接看它时用同一份散光，不然水洼里的树是黑的。
    let mat = textureLoad(material_map, p, 0);
    if canopied(Skin(c, n, mat.x, mat.y, lit.w, vec4(0.))) > 0.5 {
        let ao = shape.z * clumped(to);
        return c * canopy_room(c) * max(received(world, n, lit, ao), leaked_in(c, lit.x) * ao);
    }
    let glow = min(shining(lit.z), PLAIN_GLOW);
    if mat.y > 0.5 {
        if lit.x * lit.x * shape.z != 0. { return metal_seen(c, n, normalize(to - start), lit, shape.z) + c * glow; }
        return min(c * 1.7, vec3(1.)) * surrounding(n, lit, shape.z) + c * glow;
    }
    return c * (received(world, n, lit, shape.z) + glow);
}

// 从 `from_here` 沿 `dir` 找画面里挡在路上的东西，最远找 `limit` 格：再过去已经被会动的模型挡住了。a 是找到的把握，靠近画面边缘时变小。
// 远处一步跨好几格，会从树冠这类零碎的东西里漏过去，漏掉的像素映出亮天空，成了一片碎点。
// 所以从背后不远处擦过时先记下它，后面没有更准的就用它。近处步子细，漏不过去，不放宽，
// 不然栏杆、电线旁边会拖出一条假影子。
fn seek(from_here: vec3<f32>, dir: vec3<f32>, limit: f32) -> vec4<f32> {
    if SEEK_STEPS == 0 { return vec4(0.); }
    let last = vec2<i32>(textureDimensions(depth_map)) - 1;
    let size_f = vec2<f32>(last + 1);
    var low = 0.;
    var high = 0.;
    var in_front = true; // 上一步还在东西前面
    var hiding = 1e6; // 上一步那里的东西有多远
    var prev = DepthTap(vec2(-1), 0., 0.);
    var grazed = vec4(0.); // 擦过的东西在画面哪里，z 是把握，w 是原始深度
    var grazed_pixel = ReflectedPixel(vec2(0), vec3(0.), vec4(0.), vec4(0.));
    var grazed_cached = false;
    let use_hiz = reflection_hiz_active();
    for (var k = 0; k < SEEK_STEPS; k++) {
        // 越远步子越大。
        high = min(seek_distance(k), limit);
        var s = on_screen(from_here + dir * high);
        if s.z < lens.planes.x || any(s.xy <= vec2(0.)) || any(s.xy >= vec2(1.)) { break; }
        if use_hiz && k > 0 && k % 4 == 0 && k + 3 < SEEK_STEPS {
            let end = seek_distance(k + 3);
            if end < limit {
                let q = on_screen(from_here + dir * end);
                let slack = 1e-5 * (length(from_here) + end);
                if reflection_hiz_clear(s, q, size_f, slack) {
                    // 保留最后一步的原深度，给下一步二分和湿地候选提供准确前史。
                    k += 3;
                    high = end;
                    s = q;
                }
            }
        }
        let p_s = pixel_clamped(s.xy, size_f, last);
        var tap = prev;
        if any(p_s != prev.p) { tap = depth_tap(p_s); }
        let behind = s.z > tap.s;
        if behind && in_front {
            var near = low;
            var far = high;
            var near_tap = prev;
            var far_tap = tap;
            // 远端始终是已经读过深度的点。即使六次都只移动近端，也要保留起初的远端。
            var hit = vec4(s, tap.d);
            for (var j = 0; j < 6; j++) {
                let half = (near + far) * 0.5;
                let q = on_screen(from_here + dir * half);
                let p_q = pixel_clamped(q.xy, size_f, last);
                var qt = far_tap;
                if all(p_q == near_tap.p) { qt = near_tap; }
                else if any(p_q != far_tap.p) { qt = depth_tap(p_q); }
                if q.z > qt.s { far = half; far_tap = qt; hit = vec4(q, qt.d); }
                else { near = half; near_tap = qt; }
            }
            if any(hit.xy <= vec2(0.)) || any(hit.xy >= vec2(1.)) { break; }
            // 还差得远，说明是从它背后经过，接着找。
            let past = hit.z - far_tap.s;
            let thick = 0.12 + (far - near) * 2. + hit.z * 0.006;
            let edge = min(min(hit.x, 1. - hit.x), min(hit.y, 1. - hit.y));
            let sure = smoothstep(0., 0.08, edge) * (1. - smoothstep(0.7, 1., far / SEEK_FAR));
            let close = sure * (1. - smoothstep(0., max(high - low - 0.6, 0.) * GRAZE + 1e-4, past - thick));
            let is_hit = past < thick;
            // 同一步湿地覆盖会换掉擦过候选（close <= 0.9 时连把握也不保留），跳过无用读取。
            let overwritten = !is_hit && soaked_ground > 0. && high < limit && tap.s > hiding + 1. && close <= 0.9;
            if (is_hit || close > grazed.z) && !overwritten {
                let pixel = reflected_pixel(hit.xy, hit.w, far_tap.p);
                // 挡掉掠角自相交和细柱背面。会动的模型由 mover_ahead 单独判断。
                let facing = pixel.lit.w > 0. || dot(unfold(pixel.shape.xy), dir) <= 0.2;
                if facing && (!any_movers() || !on_mover(pixel.to)) {
                    if is_hit { return vec4(lit_at(pixel, from_here, hit.xyw, true), sure); }
                    grazed = vec4(hit.xy, close, hit.w);
                    grazed_pixel = pixel;
                    grazed_cached = true;
                }
            }
        }
        if high >= limit { break; }
        // 贴着地的射线多半先从近处的花茎、草叶背后走，一直没露过面，后面那片草木就当没碰上，映出一块亮天空。
        // 挡着它的东西一下子退远了，就是换成了后面那片，记下来；一直没换，就先算映着挡它的那样东西。
        if soaked_ground > 0. && behind && (tap.s > hiding + 1. || grazed.z <= 0.) {
            grazed = vec4(s.xy, max(grazed.z, 0.9), tap.d);
            grazed_pixel.p = tap.p;
            grazed_cached = false;
        }
        hiding = tap.s;
        prev = tap;
        in_front = !behind;
        low = high;
    }
    if grazed.z <= 0. { return vec4(0.); }
    return vec4(lit_at(grazed_pixel, from_here, grazed.xyw, grazed_cached), grazed.z);
}

// 天空和地面在反射方向上的样子。越粗糙，天空和地平线都越模糊。
fn outside(dir: vec3<f32>, rough: f32) -> vec3<f32> {
    let alpha = rough * rough;
    let clear = sky_mirror(normalize(vec3(dir.x, max(dir.y, 0.015), dir.z)), alpha);
    // 正好映着一块蓝天时，整面金属会蓝得像上了漆。磨砂的面掺进一半天光的亮度，不带颜色。
    let gray = vec3(dot(clear, vec3(0.2126, 0.7152, 0.0722)));
    let sky = mix(clear, gray * 1.1, 0.55 * (1. - day.cloud.w) * smoothstep(0.1, 0.2, rough));
    let floor_light = sky_on(vec3(0., 1., 0.)) + day.main_light.rgb * max(g.sun.y, 0.);
    let wide = 0.015 + alpha * 0.9;
    return mix(EARTH * floor_light, sky, smoothstep(-wide, wide, dir.y));
}

// 平面反出来的方向不能钻进面里。
fn above(ray: vec3<f32>, face: vec3<f32>, flat_side: bool) -> vec3<f32> {
    let sunk = 0.03 - dot(ray, face);
    if sunk > 0. && flat_side { return normalize(ray + face * sunk); }
    return ray;
}

// 按粗糙度散开几条射线取平均。light 已乘上照到东西的比例。`room` 是四周大致多亮。
// 磨砂的面一个像素只有几条射线，偶尔有一条碰上灯，那个像素就亮成一颗黄点。灯在磨砂面上的光斑
// 已经由逐盏灯的高光算过，这里碰上特别亮的东西只取到四周的几倍。
fn trace_lobe(s: Skin, face: vec3<f32>, to: vec3<f32>, v: vec3<f32>, flat_side: bool, room: f32, no_seek: bool) -> Traced {
    // 画面里找到的倒影不散开，光滑的面这边也不散，不然同一盏灯一半清楚一半是光斑。
    // 散开的程度要平缓地变：拉丝金属相邻两行粗糙度差一点，陡了就一行清楚一行全糊。
    let alpha = s.rough * s.rough * BRUSHED * smoothstep(0.1, 0.25, s.rough);
    let pixel = pixel_of(to);
    let start = to + face * (0.01 + length(to) * 0.001);
    let wide = select(alpha, alpha * 0.25, tracing.turn > 0.) + 0.002;
    let rays = select(1., tracing.rays, alpha > 0.004);
    let most = mix(64., 0.5 + 3.5 * room, smoothstep(0.02, 0.06, alpha));
    let phase = reflection_phase(s, face, to, v, vec2<i32>(pixel), flat_side, no_seek, rays);
    var hits = NO_HIT_PLAN;
    if HIT_REUSE && flat_side && rays == 2. && tracing.turn > 0. {
        hits = hit_plan(s, face, v, phase);
    }
    var count = rays;
    var sum = Traced(vec3(0.), 0., 0.);
    for (var i = 0.; i < count; i += 1.) {
        let k = select(i, 1. - i, phase == 1. || (HIT_REUSE && hits.previous_layer == 0.));
        var replay = NO_HIT_REPLAY;
        if HIT_REUSE && i == 1. && hits.read_slot != HIT_NO_SLOT && !mover_brushed && sum.found + sum.open > 0. {
            replay = hit_read(hits.read_slot, start, wide);
        }
        var ray = replay.ray;
        var seen = BodySeen(NO_BODY, vec3(0.));
        if !HIT_REUSE || !replay.valid {
            ray = above(reflect(-v, scattered(s.n, alpha * MOVER_SPREAD, pixel, k, rays)), face, flat_side);
            seen = mover_ahead(start, ray, wide, tracing.reach);
            if alpha > 0. && seen.body.t < 0. { ray = above(reflect(-v, scattered(s.n, alpha, pixel, k, rays)), face, flat_side); }
            if phase >= 0. && i == 0. && !mover_brushed && seen.body.t < 0. {
                if clear_other_layer(s.n, alpha, pixel, k, start, face, v, wide) { count = 1.; }
            }
        }
        let record = select(HIT_NO_SLOT, hits.write_slot, i == 0.);
        let one = trace_grid(start, ray, wide, seen, replay, record, k);
        // 未就绪区块或步数耗尽时补另一层，保留该像素原本能够找到的亮度。
        if PATH_REUSE && count == 1. && rays == 2. && one.found + one.open == 0. { count = 2.; }
        if one.found > 0. { sum.light += one.light * min(1., most / max(bright_of(one.light), 1e-4)) / count; }
        sum.found += one.found / count;
        sum.open += one.open / count;
    }
    if PATH_REUSE { path_single = phase >= 0. && count == 1.; }
    return sum;
}

// `around` 是照到面上的天光与灯光；看不到天的地方，倒影就按它的亮度算。
fn mirrored(skin: Skin, face: vec3<f32>, to: vec3<f32>, v: vec3<f32>, lit: vec4<f32>, ao: f32, around: vec3<f32>) -> vec3<f32> {
    // 方块边上的浅槽只斜几度，映出来却差好几格：成片的金属在每条接缝处多映一份、断开一截。
    var s = skin;
    if lit.w == 0. { s.n = normalize(mix(s.n, face, s.metal * (1. - TILT))); }
    var r = reflect(-v, s.n);
    // 凹凸的法线会让反射方向钻进方块里，那里什么也看不见，压回到表面以上。
    let under = 0.03 - dot(r, face);
    if under > 0. && lit.w == 0. { r = normalize(r + face * under); }
    let rough_cap = SEEK_ROUGH + SOAKED_SEEK * soaked_ground;
    var sure = 1. - smoothstep(rough_cap * 0.6, rough_cap, s.rough);
    // 磨砂金属的倒影由网格里散开的射线给出。画面里那份清清楚楚的只剩两三成，叠上去是一层重影，还要白找几十步。
    if tracing.steps > 0. { sure = mix(sure, smoothstep(MATTE, 1., sure), s.metal); }
    var hit = vec4(0.);
    if sure > 0. {
        let finds_mover = tracing.steps > 0. && lens.planes.z == 0.;
        var start = vec3(0.);
        if SEEK_STEPS > 0 || finds_mover { start = to + select(s.n, face, lit.w == 0.) * (0.01 + length(to) * 0.002); }
        var limit = SEEK_FAR * 2.;
        if finds_mover {
            let body = mover_ahead(start, r, 0.002, SEEK_FAR).body;
            if body.t >= 0. { limit = body.t; }
        }
        if SEEK_STEPS > 0 {
            if soaked_ground > 0. && s.rough > SEEK_ROUGH * 0.6 {
                // 水膜填平了细小的坑洼，照原样的法线、只找一条，倒影会碎成一粒粒黑白点。
                let film = normalize(mix(s.n, face, 0.75));
                let pixel = pixel_of(to);
                let alpha = s.rough * s.rough * BRUSHED;
                for (var k = 0.; k < SOAKED_RAYS; k += 1.) {
                    let bent = scattered(film, alpha, pixel, k, SOAKED_RAYS);
                    let one = seek(start, above(reflect(-v, bent), face, true), limit);
                    hit += vec4(one.rgb * one.a, one.a) / SOAKED_RAYS;
                }
                hit = vec4(hit.rgb / max(hit.a, 1e-4), hit.a);
            } else { hit = seek(start, r, limit); }
        }
    }
    let hit_mix = hit.a * sure;
    // 画面里没有把握的部分在体素网格和会动的模型里找。画水中倒影时用的是另一台相机，省掉。
    var trust = 1. - smoothstep(tracing.rough * 0.6, tracing.rough, s.rough);
    let check_trace = tracing.steps > 0. && trust > 0. && hit_mix < 0.99 && lens.planes.z == 0.;
    var gloss_top = -1.;
    // 叶片反光极弱，找到了也多半看不出来，不找；湿了或斜着看时反光变强，照样找。砖墙这类实心的面不省。
    if check_trace && s.thin > 0. {
        let gloss = glossiness(s, v);
        gloss_top = max(gloss.r, max(gloss.g, gloss.b));
        trust *= smoothstep(FAINT, FAINT * 2., trust * gloss_top);
    }
    var known = 0.;
    var traced = Traced(vec3(0.), 0., 0.);
    if check_trace && trust > 0. {
        traced = trace_lobe(s, face, to, v, lit.w == 0., bright_of(around), sure == 0.);
        // 一路没有挡住就是真的看得见外面，不管这个面自己照不照得到天。
        known = trust * (traced.found + traced.open);
    }
    // 反光弱到看不出映着什么的面照常累积。
    if mover_brushed {
        if gloss_top < 0. {
            let gloss = glossiness(s, v);
            gloss_top = max(gloss.r, max(gloss.g, gloss.b));
        }
        mirror_wary = MIRROR_FRESH * smoothstep(0.03, 0.12, gloss_top);
    }
    // 散开得比材质该有的窄（见 BRUSHED），没散到的那部分按照在面上的光补，同一面墙上的明暗才接得上。
    let blunt = BLUNT * s.metal * smoothstep(0.1, 0.25, s.rough);
    if hit_mix >= 1. { return mix(hit.rgb, around, blunt); }
    let sky_weight = lit.x * lit.x * ao;
    var far = vec3(0.);
    if (sky_weight > 0. && known != 1.) || (traced.open > 0. && trust > 0.) {
        // 积水近乎镜面，环境贴图不够细，云单独算。
        far = outside(r, s.rough);
        if s.rough < 0.16 && r.y > 0.02 {
            far = mix(reflected_clouds(to + g.eye_time.xyz, r, far), far, smoothstep(0.1, 0.16, s.rough));
        }
    }
    // 屋里四周不是白墙，映出来比照在面上的光暗。
    let seen = mix(around * 0.5, far, sky_weight) * (1. - known) + (traced.light + far * traced.open) * trust;
    return mix(mix(seen, hit.rgb, hit_mix), around, blunt);
}
