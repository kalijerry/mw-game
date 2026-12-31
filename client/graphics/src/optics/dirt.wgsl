// 镜头污渍遮罩：程序生成的灰尘斑和细划痕，建一次存起来。
fn hash(cell: vec2<f32>, salt: f32) -> vec4<f32> {
    let n = vec4<f32>(
        dot(cell, vec2<f32>(127.1, 311.7)), dot(cell, vec2<f32>(269.5, 183.3)),
        dot(cell, vec2<f32>(419.2, 371.9)), dot(cell, vec2<f32>(97.3, 229.1)));
    return fract(sin(n + salt) * 43758.547);
}

// 每格至多一个斑，位置、大小、浓淡随机；查周围九格，斑不会被格线切断。
fn specks(v: vec2<f32>, scale: f32, salt: f32, chance: f32) -> f32 {
    let q = v * scale;
    var sum = 0.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let cell = floor(q) + vec2<f32>(f32(x), f32(y));
            let h = hash(cell, salt);
            if h.w > chance { continue; }
            let r = 0.08 + 0.42 * h.z * h.z;
            let d = length(q - cell - h.xy) / r;
            // 实心的淡斑，边上略深。
            sum += (1.0 - smoothstep(0.55, 1.0, d)) * (0.3 + 0.5 * h.w / chance) * (0.6 + 0.4 * d);
        }
    }
    return sum;
}

fn scratches(v: vec2<f32>, pixel: f32) -> f32 {
    var sum = 0.0;
    for (var i = 0; i < 14; i++) {
        let h = hash(vec2<f32>(f32(i), 3.0), 11.0);
        let k = hash(vec2<f32>(f32(i), 7.0), 23.0);
        let dir = vec2<f32>(cos(k.x * 6.283), sin(k.x * 6.283));
        let rel = v - h.xy * vec2<f32>(u.view.x, 1.0);
        let t = dot(rel, dir) / (0.03 + 0.11 * h.z);
        if abs(t) >= 1.0 { continue; }
        let bend = (k.y - 0.5) * 0.02 * (1.0 - t * t);
        let d = abs(dot(rel, vec2<f32>(-dir.y, dir.x)) - bend);
        sum += (1.0 - smoothstep(0.0, max(pixel, 0.0016), d)) * (1.0 - t * t) * 0.35;
    }
    return sum;
}

@fragment fn grime(in: Screen) -> @location(0) vec4<f32> {
    let v = in.uv * vec2<f32>(u.view.x, 1.0);
    let pixel = fwidth(v.y);
    let dust = specks(v, 7.0, 1.0, 0.35) * 0.7 + specks(v, 17.0, 5.0, 0.3)
        + specks(v, 41.0, 9.0, 0.22) * 0.8;
    // 镜头边上比中间脏。
    let rim = 0.45 + 0.8 * smoothstep(0.1, 0.75, length(in.uv - 0.5));
    let m = (dust * 0.8 + scratches(v, pixel) + 0.08) * rim;
    return vec4<f32>(clamp(m, 0.0, 1.0), 0.0, 0.0, 1.0);
}
