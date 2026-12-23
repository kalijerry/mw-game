// 固定机位：逐像素累积当前帧样本，给出 24 个特征。与离线的 still.cpp 一一对应。

@group(0) @binding(1) var<storage, read> history: array<vec4u>;
@group(0) @binding(2) var<storage, read> exposure: array<f32>;

struct State {
    // 颜色和（rgb、权重）、偏移 x、y、权重平方和、绿色二阶矩。
    narrow: array<f32, 8>,
    wide: vec4f,
}

@group(0) @binding(3) var<storage, read_write> states: array<State>;
@group(0) @binding(4) var<storage, read_write> features: array<array<u32, 12>>;

struct Narrow {
    c: vec3f,
    mass: f32,
    x: f32,
    y: f32,
    energy: f32,
    green2: f32,
}

fn kernel(d2: f32, sigma: f32) -> f32 {
    return exp(-0.5 * d2 / sq(sigma));
}

fn load(slot: u32, x: i32, y: i32) -> vec4u {
    return history[slot * frame.size.x * frame.size.y + u32(y) * frame.size.x + u32(x)];
}

fn shown(v: vec4u) -> vec3f {
    return vec3f(unpack2x16float(v.x), unpack2x16float(v.y).x);
}

// 按曝光比换算累积和；返回绿色通道的导数。
fn expose_sum(c: ptr<function, vec3f>, mass: f32, ratio: f32) -> f32 {
    var derivative = 1.0;
    if (mass > 0.0 && ratio != 1.0) {
        for (var k = 0; k < 3; k++) {
            let t = clamp((*c)[k] / mass, 0.0, 1.0);
            let denom = 1.0 + (ratio - 1.0) * safe_pow(t, 1.0 / 0.82);
            let factor = safe_pow(ratio / denom, 0.82);
            (*c)[k] *= factor;
            if (k == 1) {
                derivative = factor / denom;
            }
        }
    }
    return derivative;
}

fn written(c: vec3f, mass: f32) -> vec3f {
    return power(clamp(c / mass, vec3f(0.0), vec3f(1.0)), 1.0 / (0.82 * 2.2));
}

@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3u) {
    if (id.x >= frame.size.z || id.y >= frame.size.w) {
        return;
    }
    // 预热时读上一帧的槽位。
    var slot = frame.info.x;
    var j = frame.pose[0].a.xy;
    var ratio = 1.0;
    if (frame.flags.w == 1u) {
        slot = frame.info.y;
        j = frame.pose[1].a.xy;
    } else if (frame.flags.x == 0u) {
        ratio = exposure[frame.info.x] / exposure[frame.info.y];
    }
    let w = i32(frame.size.x);
    let h = i32(frame.size.y);
    let rx = (f32(id.x) + 0.5) * 0.5 + j.x;
    let ry = (f32(id.y) + 0.5) * 0.5 + j.y;
    let px = clamp(i32(rx), 0, w - 1);
    let py = clamp(i32(ry), 0, h - 1);
    let bx = i32(floor(rx - 0.5));
    let by = i32(floor(ry - 0.5));
    let g = load(slot, px, py);
    let speed = length(unpack2x16float(g.w));
    let reaction = unpack2x16float(g.y).y;
    var live = (1.0 - reaction) * exp(-speed * 12.0);
    if (speed > 0.2) {
        live = 0.0;
    }
    let gate = 0.999 * live;

    let at = id.y * frame.size.z + id.x;
    var stored: State;
    if (frame.flags.x == 0u) {
        stored = states[at];
    }
    var box_c = stored.wide.rgb;
    var box_m = stored.wide.a;
    var n = Narrow(
        vec3f(stored.narrow[0], stored.narrow[1], stored.narrow[2]),
        stored.narrow[3], stored.narrow[4], stored.narrow[5], stored.narrow[6], stored.narrow[7],
    );
    {
        let held = min(gate, 8.0 / max(0.01, box_m));
        _ = expose_sum(&box_c, box_m, ratio);
        box_c *= held;
        box_m *= held;
        var variance = 0.0;
        if (n.mass > 0.0) {
            variance = max(0.0, n.green2 / n.mass - sq(n.c.g / n.mass));
        }
        let kept = min(gate, 8.0 / max(0.01, n.mass));
        var c = n.c;
        let derivative = expose_sum(&c, n.mass, ratio);
        n.c = c * kept;
        n.mass *= kept;
        n.green2 = 0.0;
        if (n.mass > 0.0) {
            n.green2 = n.mass * (variance * sq(derivative) + sq(n.c.g / n.mass));
        }
        n.x *= kept;
        n.y *= kept;
        n.energy *= kept * kept;
    }
    var shown_n = n;
    var shown_c = box_c;
    var shown_m = box_m;
    var now_c = vec3f(0.0);
    var now_m = 0.0;
    for (var l = 0; l < 2; l++) {
        for (var k = 0; k < 2; k++) {
            let q = load(slot, clamp(bx + k, 0, w - 1), clamp(by + l, 0, h - 1));
            let c = power(shown(q), 2.2 * 0.82);
            let react = unpack2x16float(q.y).y;
            let dx = f32(bx + k) + 0.5 - rx;
            let dy = f32(by + l) + 0.5 - ry;
            let d2 = dx * dx + dy * dy;
            let near = kernel(d2, 0.365);
            now_c += c * near;
            now_m += near;
            let box = clamp(0.5 + (0.25 - abs(dx)) / 0.18, 0.0, 1.0)
                * clamp(0.5 + (0.25 - abs(dy)) / 0.18, 0.0, 1.0);
            let a = kernel(d2, 0.218);
            let b = box + 0.035 * kernel(d2, 0.36);
            shown_n.c += c * a;
            shown_n.mass += a;
            shown_n.x += dx * a;
            shown_n.y += dy * a;
            shown_n.energy += a * a;
            shown_n.green2 += a * sq(c.g);
            shown_c += c * b;
            shown_m += b;
            // 当前像素仍显示雨丝，只阻止高反应样本污染后续帧。
            if (react < 0.8) {
                n.c += c * a;
                n.mass += a;
                n.x += dx * a;
                n.y += dy * a;
                n.energy += a * a;
                n.green2 += a * sq(c.g);
                box_c += c * b;
                box_m += b;
            }
        }
    }
    if (live == 0.0) {
        n = Narrow();
        box_c = vec3f(0.0);
        box_m = 0.0;
    }
    states[at] = State(
        array<f32, 8>(n.c.r, n.c.g, n.c.b, n.mass, n.x, n.y, n.energy, n.green2),
        vec4f(box_c, box_m),
    );
    if (frame.flags.w == 1u) {
        return;
    }
    var out: array<f32, 24>;
    let current = written(now_c, now_m);
    // 第二路是离本像素最近的原始样本。
    let near_x = clamp(i32(rx), 0, w - 1);
    let near_y = clamp(i32(ry), 0, h - 1);
    let raw = shown(load(slot, near_x, near_y));
    let narrow = written(shown_n.c, shown_n.mass);
    let wide = written(shown_c, shown_m);
    for (var k = 0; k < 3; k++) {
        out[k] = current[k];
        out[3 + k] = raw[k];
        out[6 + k] = narrow[k];
        out[9 + k] = wide[k];
    }
    out[12] = 2.0 * (f32(px) + 0.5 - rx);
    out[13] = 2.0 * (f32(py) + 0.5 - ry);
    out[14] = speed / (speed + 0.45);
    out[15] = reaction;
    let m = shown_n.mass;
    out[16] = 3.0 * shown_n.x / m;
    out[17] = 3.0 * shown_n.y / m;
    out[18] = sqrt(shown_n.energy) / m;
    out[19] = 5.0 * sqrt(max(0.0, shown_n.green2 / m - sq(shown_n.c.g / m)));
    for (var k = 0; k < 4; k++) {
        out[20 + k] = out[16 + k];
    }
    var packed: array<u32, 12>;
    for (var k = 0; k < 12; k++) {
        packed[k] = pack2x16float(vec2f(out[2 * k], out[2 * k + 1]));
    }
    features[at] = packed;
}
