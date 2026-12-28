// 水面在当前画面里找倒影。绑定和 `ahead_of`、`behind_at` 在 water.wgsl。
// `away` 是碰到的东西沿视线方向有多远，`at` 是它相对相机的位置。
struct Echo { color: vec3<f32>, seen: f32, away: f32, at: vec3<f32> }

fn found(uv: vec2<f32>, away: f32) -> Echo {
    let edge = min(uv, 1. - uv);
    return Echo(behind_at(uv), smoothstep(0., 0.02, edge.x) * smoothstep(0., 0.04, edge.y), away,
        (lens.corner.xyz + lens.right.xyz * uv.x + lens.down.xyz * uv.y) * away);
}

// 沿反射方向在画面里找挡住它的东西。`start` 相对相机。比 `least` 近的结果反正不用时，
// 光线在画面里走不到那么远就不找了；都要用就填 0。
fn screen_echo(start: vec3<f32>, dir: vec3<f32>, jitter: f32, least: f32) -> Echo {
    return echo_in(start, dir, jitter, ECHO_STEPS, least);
}

// 反射方向在画面里的那条线：从 `foot` 走 `way`，`cut` 是走到画面边缘的几成。
struct EchoLine {
    foot: vec2<f32>,
    way: vec2<f32>,
    size: vec2<f32>,
    cut: f32,
    near: f32,     // 起点沿视线方向多远
    turns: vec2<f32>, // 起点和尽头距离的倒数
    lost: bool,    // 不用找
}

// 走到哪了。
struct EchoWalk {
    before: f32,
    z_before: f32,
    hidden: bool,
}

fn echo_line(start: vec3<f32>, dir: vec3<f32>, least: f32) -> EchoLine {
    var o: EchoLine;
    o.lost = true;
    let a = g.eye_proj * vec4(start, 1.);
    // 往镜头后面去的射线截在近裁剪面之前。
    var reach = 600.;
    let b_dir = g.eye_proj * vec4(dir, 0.);
    if b_dir.w < 0. { reach = min(reach, (a.w - 0.1) / -b_dir.w); }
    if reach <= 0. { return o; }
    let b = a + b_dir * reach;
    o.size = vec2<f32>(textureDimensions(behind_depth));
    o.foot = vec2(a.x, -a.y) / a.w * 0.5 + 0.5;
    // 截到画面边缘，步子都花在画面里。
    let d = vec2(b.x, -b.y) / b.w * 0.5 + 0.5 - o.foot;
    let room = select(vec2(0.) - o.foot, vec2(1.) - o.foot, d > vec2(0.)) / select(d, vec2(1e-6), abs(d) < vec2(1e-6));
    o.way = d;
    o.cut = clamp(min(room.x, room.y), 0., 1.);
    o.near = a.w;
    o.turns = vec2(1. / a.w, 1. / b.w);
    // 深度沿途只增或只减，最远不是起点就是尽头。
    o.lost = max(a.w, echo_ahead(o, o.cut)) < least;
    return o;
}

// 走到 `t` 时沿视线方向有多远。
fn echo_ahead(l: EchoLine, t: f32) -> f32 { return 1. / mix(l.turns.x, l.turns.y, t); }

// 第 `k` 步走到几成。起点附近走得细，贴着水面的东西才接得上。
// 最后一步正好落在尽头，远处的东西都挤在那里。
fn echo_along(l: EchoLine, k: i32, jitter: f32, steps: i32) -> f32 {
    let x = min((f32(k) - 1. + jitter) / f32(steps), 1.);
    return l.cut * x * mix(x, 1., 0.35);
}

// 走到 `t`，碰上东西就返回那里在画面上的位置和多远，没碰上时 z 为负。
fn echo_step(l: EchoLine, w: ptr<function, EchoWalk>, t: f32) -> vec3<f32> {
    let uv = l.foot + l.way * t;
    let z = echo_ahead(l, t);
    let there = ahead_of(textureLoad(behind_depth, vec2<i32>(uv * l.size), 0));
    if (*w).hidden && z > there {
        // 从近处的东西背后穿出来时已经越过了更远的那个面，也算碰上；仍在背后的不算。
        if (*w).z_before < there + 0.25 + 0.03 * z { return vec3(uv, z); }
    } else if z > there {
        // 二分找到交点，再看是不是真的碰上，而不是从它背后穿过。
        var lo = (*w).before;
        var hi = t;
        for (var m = 0; m < 6; m++) {
            let mid = 0.5 * (lo + hi);
            let q = vec2<i32>((l.foot + l.way * mid) * l.size);
            if echo_ahead(l, mid) > ahead_of(textureLoad(behind_depth, q, 0)) { hi = mid; } else { lo = mid; }
        }
        let hit = l.foot + l.way * hi;
        let zh = echo_ahead(l, hi);
        let gap = zh - ahead_of(textureLoad(behind_depth, vec2<i32>(hit * l.size), 0));
        if gap < 0.25 + 0.03 * zh { return vec3(hit, zh); }
    }
    *w = EchoWalk(t, z, z > there);
    return vec3(0., 0., -1.);
}

// `steps` 要写常数。冰和玻璃走得更细，用 clear_echo.wgsl 里能整段跳过的那个。
fn echo_in(start: vec3<f32>, dir: vec3<f32>, jitter: f32, steps: i32, least: f32) -> Echo {
    let none = Echo(vec3(0.), 0., 0., vec3(0.));
    if steps == 0 { return none; }
    let line = echo_line(start, dir, least);
    if line.lost { return none; }
    var walk = EchoWalk(0., line.near, false);
    for (var k = 1; k <= steps + 1; k++) {
        let hit = echo_step(line, &walk, echo_along(line, k, jitter, steps));
        if hit.z >= 0. { return found(hit.xy, hit.z); }
    }
    return none;
}
