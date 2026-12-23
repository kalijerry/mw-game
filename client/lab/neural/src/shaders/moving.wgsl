// 走动：沿运动回查历史帧，给出 24 个特征。与离线的 motion.cpp 稀疏模式一一对应：
// 本帧和前一帧各取四点，更早的帧只取最近一点。

@group(0) @binding(1) var<storage, read> history: array<vec4u>;
@group(0) @binding(2) var<storage, read> exposure: array<f32>;
@group(0) @binding(4) var<storage, read_write> features: array<array<u32, 12>>;

struct Pixel {
    c: vec3f,
    depth: f32,
    m: vec2f,
    reaction: f32,
}

struct Sum {
    rgb: vec3f,
    total: f32,
    dx: f32,
    dy: f32,
    squares: f32,
    spread: f32,
}

var<private> ratios: array<f32, 12>;
var<private> sums: array<Sum, 4>;

fn add(j: i32, c: vec3f, w: f32, x: f32, y: f32) {
    sums[j].rgb += w * c;
    sums[j].total += w;
    sums[j].dx += w * x;
    sums[j].dy += w * y;
    sums[j].squares += w * w;
    sums[j].spread += w * c.g * c.g;
}

fn kernel(d2: f32, sigma: f32) -> f32 {
    return exp(-0.5 * d2 / sq(sigma));
}

fn fetch(i: u32, x: i32, y: i32) -> Pixel {
    let slot = u32(frame.pose[i].a.z);
    let v = history[slot * frame.size.x * frame.size.y + u32(y) * frame.size.x + u32(x)];
    let b = unpack2x16float(v.y);
    let base = power(vec3f(unpack2x16float(v.x), b.x), 2.2);
    let ratio = ratios[i];
    let c = power(base * ratio / (1.0 + base * (ratio - 1.0)), 0.82);
    return Pixel(c, bitcast<f32>(v.z), unpack2x16float(v.w), b.y);
}

// 上一帧沿视线的距离：深度换回裁剪值，再过重投影矩阵末行。
fn step_back(i: u32, g: Pixel, px: i32, py: i32) -> vec2f {
    let pose = frame.pose[i];
    let near = pose.p.x;
    let far = pose.p.y;
    var z = 1.0;
    if (g.depth < 1.5 * far) {
        z = (far - near * far / g.depth) / (far - near);
    }
    let w = f32(frame.size.x);
    let h = f32(frame.size.y);
    let scale = pose.z.x * (2.0 * (f32(px) + 0.5) / w - 1.0)
        + pose.z.y * (1.0 - 2.0 * (f32(py) + 0.5) / h) + pose.z.z * (z - 1.0) + pose.z.w;
    var depth = g.depth * scale;
    if (z >= 1.0) {
        depth = 2.0 * far;
    }
    return vec2f(depth, scale);
}

@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3u) {
    if (id.x >= frame.size.z || id.y >= frame.size.w) {
        return;
    }
    let n = frame.info.z;
    let now = exposure[u32(frame.pose[0].a.z)];
    for (var i = 0u; i < n; i++) {
        ratios[i] = now / exposure[u32(frame.pose[i].a.z)];
    }
    let w = i32(frame.size.x);
    let h = i32(frame.size.y);
    var out: array<f32, 24>;
    for (var j = 0; j < 4; j++) {
        sums[j] = Sum();
    }
    var ax = (f32(id.x) + 0.5) * 0.5;
    var ay = (f32(id.y) + 0.5) * 0.5;
    var live = 1.0;
    var short_live = 1.0;
    var depth = 0.0;
    var travel = 0.0;
    var constraint = 0.0;
    var sky = false;
    var low = vec3f(1.0);
    var high = vec3f(0.0);
    for (var i = 0u; i < n; i++) {
        if (ax < 0.0 || ay < 0.0 || ax >= f32(w) || ay >= f32(h) || live < 0.002) {
            break;
        }
        let pose = frame.pose[i];
        let walking = pose.a.w > 0.5;
        let far = pose.p.y;
        let rx = ax + pose.a.x;
        let ry = ay + pose.a.y;
        let px = clamp(i32(rx), 0, w - 1);
        let py = clamp(i32(ry), 0, h - 1);
        let bx = i32(floor(rx - 0.5));
        let by = i32(floor(ry - 0.5));
        let g = fetch(i, px, py);
        let speed = length(g.m);
        if (i >= 2u) {
            // 旧帧只找最接近的子像素，不重复读取其余三个远处样本。
            let rel = abs(g.depth - depth) / max(0.025, depth);
            if ((rel > 0.4 && (constraint > 0.3 || sky)) || (g.depth < 0.55 * depth && walking)) {
                break;
            }
            let visible = 1.0 / (1.0 + sq(rel * 2.5));
            let reaction = max(0.0, 1.0 - g.reaction);
            let gate = live * (1.0 - 0.82 * g.reaction);
            let sx = f32(px) + 0.5 - rx;
            let sy = f32(py) + 0.5 - ry;
            let d2 = sx * sx + sy * sy;
            let guard = max(constraint, select(0.0, 1.0, sky));
            var strict_w = 1.0 / (1.0 + sq(rel / 0.105));
            if (sky) {
                strict_w = select(0.0, 1.0, g.depth > 1.5 * far);
            }
            let agree = (0.2 + 0.8 * visible) * (1.0 - guard) + strict_w * guard;
            let broad = exp(-5.555556 * d2);
            let weight = short_live * visible * broad;
            let safe = clamp(g.c, low - 0.035, high + 0.035);
            sums[1].total += weight;
            sums[1].rgb += safe * weight;
            let mass = gate * agree;
            add(2, safe, mass * exp(-10.521 * d2), sx, sy);
            let box = clamp((0.34 - abs(sx)) * 5.555556, 0.0, 1.0)
                * clamp((0.34 - abs(sy)) * 5.555556, 0.0, 1.0);
            add(3, safe, mass * (box + 0.035 * broad), sx, sy);
            let back = step_back(i, g, px, py);
            if (back.y <= 0.0) {
                break;
            }
            depth = back.x;
            short_live *= 0.80 * reaction * min(1.0, 4.0 * visible);
            live *= select(0.927, 0.999, speed < 0.002) * reaction * min(1.0, 12.0 * visible);
            live *= 1.0 - 0.42 * constraint;
            short_live *= 1.0 - 0.40 * constraint;
            ax += g.m.x;
            ay += g.m.y;
            continue;
        }
        if (i == 0u) {
            travel = speed;
            sky = g.depth >= 1.5 * far;
            out[12] = (f32(px) + 0.5 - rx) * 2.0;
            out[13] = (f32(py) + 0.5 - ry) * 2.0;
            out[14] = speed / (speed + 0.45);
            out[15] = g.reaction;
        }
        var best = 0.0;
        var flow = vec2f(0.0);
        var flow_w = 0.0;
        // 单独判断视差突变。平移时天空运动可能为零，不能把零运动当成无遮挡。
        var edge = 0.0;
        let translated = i > 0u && frame.pose[i - 1u].a.w > 0.5;
        var farthest = 0.0;
        if (walking || translated) {
            for (var dy = 0; dy < 2; dy++) {
                for (var dx = 0; dx < 2; dx++) {
                    let q = fetch(i, clamp(bx + dx, 0, w - 1), clamp(by + dy, 0, h - 1));
                    farthest = max(farthest, q.depth);
                    let dv = sq(g.m.x - q.m.x) + sq(g.m.y - q.m.y);
                    let gap = abs(g.depth - q.depth) / max(g.depth, q.depth);
                    edge = max(edge, clamp((dv - 0.035) * 3.0, 0.0, 1.0) * min(1.0, gap * 6.0));
                }
            }
        }
        // 整个旧采样足迹都是更近的遮挡面时，禁止跨过遮挡继续搜索。
        if (translated && farthest + 0.04 * depth + 0.02 < depth) {
            break;
        }
        constraint = max(constraint, edge);
        let nearest = abs(g.depth - depth) / max(0.025, depth);
        if (i > 0u && walking && nearest > 0.4 && (constraint > 0.3 || sky)) {
            break;
        }
        for (var dy = 0; dy < 2; dy++) {
            for (var dx = 0; dx < 2; dx++) {
                let p = fetch(i, clamp(bx + dx, 0, w - 1), clamp(by + dy, 0, h - 1));
                let sx = f32(bx + dx) + 0.5 - rx;
                let sy = f32(by + dy) + 0.5 - ry;
                let d2 = sx * sx + sy * sy;
                if (sq(g.m.x - p.m.x) + sq(g.m.y - p.m.y) < 0.08) {
                    let f = (1.0 - abs(sx)) * (1.0 - abs(sy));
                    flow_w += f;
                    flow += p.m * f;
                }
                if (i == 0u) {
                    low = min(low, p.c);
                    high = max(high, p.c);
                    add(0, p.c, kernel(d2, 0.365), sx, sy);
                }
                let rel = abs(p.depth - depth) / max(0.025, depth);
                var visible = 1.0;
                if (i > 0u) {
                    visible = 1.0 / (1.0 + sq(rel * 2.5));
                }
                best = max(best, visible);
                var gate = live;
                if (i > 0u) {
                    gate = live * (1.0 - 0.82 * p.reaction);
                }
                let clipped = clamp(p.c, low - 0.05, high + 0.05);
                // 短时宽核与长时窄核并存，供网络按位置选择。
                var agree = visible;
                if (travel < 0.002) {
                    agree = 1.0;
                }
                var guard = 0.0;
                if (i > 0u && walking) {
                    guard = max(constraint, select(0.0, 1.0, sky));
                }
                var strict_w = 1.0 / (1.0 + sq(rel / 0.105));
                if (sky) {
                    strict_w = select(0.0, 1.0, p.depth > 1.5 * far);
                }
                agree = (0.2 + 0.8 * agree) * (1.0 - guard) + strict_w * guard;
                add(1, clipped, short_live * visible * kernel(d2, select(0.36, 0.30, i > 0u)), sx, sy);
                let slack = 0.016 + 0.25 * (high - low);
                let bounded = clamp(p.c, low - slack, high + slack);
                let safe = p.c + (bounded - p.c) * guard;
                add(2, safe, gate * agree * kernel(d2, 0.218), sx, sy);
                let box = clamp((0.34 - abs(sx)) / 0.18, 0.0, 1.0)
                    * clamp((0.34 - abs(sy)) / 0.18, 0.0, 1.0);
                add(3, safe, gate * (box + 0.035 * kernel(d2, 0.36)) * agree, sx, sy);
            }
        }
        let back = step_back(i, g, px, py);
        depth = back.x;
        let active_w = max(0.0, 1.0 - g.reaction);
        short_live *= 0.80 * active_w * min(1.0, 4.0 * best);
        live *= select(0.927, 0.999, speed < 0.002) * active_w;
        if (i > 0u && speed >= 0.002) {
            live *= min(1.0, 12.0 * best);
        }
        if (back.y <= 0.0) {
            break;
        }
        live *= 1.0 - 0.42 * constraint;
        short_live *= 1.0 - 0.40 * constraint;
        var go = g.m;
        if (flow_w > 0.0) {
            go = flow / flow_w;
        }
        ax += go.x;
        ay += go.y;
    }
    for (var j = 0; j < 4; j++) {
        let c = power(clamp(sums[j].rgb / sums[j].total, vec3f(0.0), vec3f(1.0)), 1.0 / (0.82 * 2.2));
        for (var k = 0; k < 3; k++) {
            out[3 * j + k] = c[k];
        }
    }
    for (var j = 0; j < 2; j++) {
        let s = sums[2 + j];
        out[16 + 4 * j] = s.dx / s.total * 3.0;
        out[17 + 4 * j] = s.dy / s.total * 3.0;
        out[18 + 4 * j] = sqrt(s.squares) / s.total;
        out[19 + 4 * j] = sqrt(max(0.0, s.spread / s.total - sq(s.rgb.g / s.total))) * 5.0;
    }
    var packed: array<u32, 12>;
    for (var k = 0; k < 12; k++) {
        packed[k] = pack2x16float(vec2f(out[2 * k], out[2 * k + 1]));
    }
    features[id.y * frame.size.z + id.x] = packed;
}
