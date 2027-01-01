// 同一列的受光电荷只累计一次。每个工作组并行读 32 列，每列分 8 段归约。
@group(0) @binding(0) var image: texture_2d<f32>;
@group(0) @binding(1) var previous: texture_2d<f32>;
struct Controls {
    sensor: vec4<f32>, // 暗部增益、垂直拖尾、散粒、暗部噪声
    grain: vec4<f32>, // 色块、列、坏点、色度采样格式
    codec: vec4<f32>, // 色度溢出、块量化、边界振铃、隔行强度
    timing: vec4<f32>, // 场号、历史有效、掉帧、采样时已解码
    enabled: vec4<f32>,
}
@group(0) @binding(2) var<uniform> c: Controls;
@group(0) @binding(3) var<storage, read> streak: array<vec4<f32>>;
@group(0) @binding(4) var<storage, read_write> sums: array<vec4<f32>>;
var<workgroup> partial: array<vec3<f32>, 256>;

@compute @workgroup_size(32, 8)
fn vertical(@builtin(global_invocation_id) lane: vec3<u32>, @builtin(local_invocation_index) i: u32) {
    let size = textureDimensions(image);
    var sum = vec3(0.);
    if lane.x < size.x {
        for (var y = lane.y; y < size.y; y += 8u) {
            let color = textureLoad(image, vec2<u32>(lane.x, y), 0).rgb;
            let hot = smoothstep(0.86, 1., max(color.r, max(color.g, color.b)));
            sum += color * hot;
        }
    }
    partial[i] = sum;
    workgroupBarrier();
    if lane.y == 0u && lane.x < size.x {
        for (var j = 32u; j < 256u; j += 32u) { sum += partial[i + j]; }
        sums[lane.x] = vec4(sum / f32(size.y), 0.);
    }
}

@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    return vec4(f32((i << 1u) & 2u) * 2. - 1., f32(i & 2u) * 2. - 1., 0., 1.);
}

fn random(key: u32) -> f32 {
    var n = (key ^ (key >> 16u)) * 0x7feb352du;
    n = (n ^ (n >> 15u)) * 0x846ca68bu;
    return f32((n ^ (n >> 16u)) >> 8u) / 16777216.;
}

fn luma(rgb: vec3<f32>) -> f32 { return dot(rgb, vec3(0.299, 0.587, 0.114)); }

// 在显示信号上做色度抽样。读整组前先收边，兼容不足 4 像素的尾组。
fn signal(p: vec2<i32>) -> vec3<f32> {
    let xy = clamp(p, vec2(0), vec2<i32>(textureDimensions(image)) - 1);
    var rgb = textureLoad(image, xy, 0).rgb;
    if c.timing.y > 0. && c.codec.w + c.timing.z > 0. {
        let odd = ((xy.y + i32(c.timing.x)) & 1) != 0;
        let weight = select(0., c.codec.w, odd);
        let old = max(c.timing.z, weight);
        if old > 0. { rgb = mix(rgb, textureLoad(previous, xy, 0).rgb, old); }
    }
    if c.timing.w > 0. { return sqrt(max(rgb, vec3(0.))); }
    return rgb;
}

fn chroma(p: vec2<i32>, rgb: vec3<f32>) -> vec3<f32> {
    var low = rgb;
    if c.grain.w > 0. {
        // 翻转组内的两个低位访问其余三点，复用中心采样。尾组由 signal 钳到边缘。
        let a = p ^ vec2(1,0);
        let b = p ^ select(vec2(0,1), vec2(2,0), c.grain.w == 1.);
        low = 0.25 * (rgb + signal(a) + signal(b) + signal(b ^ vec2(1,0)));
    }
    if c.codec.x > 0. {
        low = mix(low, signal(p - vec2(3,0)), 0.7 * c.codec.x);
    }
    return low + (luma(rgb) - luma(low));
}

fn sensor(rgb: vec3<f32>, p: vec2<i32>, seed: u32) -> vec3<f32> {
    let lum = clamp(luma(rgb), 0., 1.);
    let id = u32(p.x) * 0x8da6b343u ^ u32(p.y) * 0xd8163841u;
    // 独立的时变光子噪声、暗电流噪声和粗尺度偏色。列偏移和坏点固定在传感器上。
    let shot = (random(id ^ seed) + random(id ^ seed ^ 0xbf58476du) - 1.) * sqrt(lum);
    let dark = (random(id ^ seed ^ 0x94d049bbu) - 0.5) * (1. - lum);
    let col = random(u32(p.x) + 12345u) - 0.5;
    var color = rgb + 0.18 * (shot * c.sensor.z + dark * c.sensor.w) + 0.13 * col * c.grain.y;
    if c.grain.x > 0. {
        let spot = u32(p.x >> 2u) * 0x9e3779b9u + u32(p.y >> 2u) + seed;
        let stain = vec3(random(spot), random(spot + 37u), random(spot + 89u));
        color += (stain - luma(stain)) * c.grain.x * 0.17;
    }
    if c.grain.z > 0. && random(id ^ 0xc2b2ae35u) < c.grain.z * 0.001 {
        color = vec3(select(0., 1., random(id) > 0.5));
    }
    return color;
}

@fragment fn play(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let p = vec2<i32>(at.xy);
    let rgb = signal(p);
    let y = luma(rgb);
    let seed = u32(c.timing.x) * 0x9e3779b9u;
    var color = rgb;
    if c.grain.w + c.codec.x > 0. { color = chroma(p, rgb); }
    if c.sensor.x > 0. { color *= 1. + c.sensor.x * 2.2 * (1. - smoothstep(0., 0.65, y)); }
    if c.sensor.y > 0. {
        let line = streak[p.x].rgb;
        color += c.sensor.y * line / (0.14 + line);
    }
    if c.enabled.x > 0. { color = sensor(color, p, seed); }
    if c.codec.y > 0. {
        let tile = p >> vec2(3u);
        let level = random(u32(tile.x) * 7321u + u32(tile.y));
        let step = (0.025 + 0.085 * level) * c.codec.y;
        color += round(y / step) * step - y;
    }
    if c.codec.z > 0. {
        let edge = 2. * y - luma(signal(p + vec2(1,0))) - luma(signal(p - vec2(1,0)));
        let buzz = random(seed ^ (u32(p.y) * 8191u + u32(p.x))) - 0.5;
        color += edge * buzz * c.codec.z * 0.6;
    }
    color = clamp(color, vec3(0.), vec3(1.));
    return vec4(select(color, color * color, c.timing.w > 0.), 1.);
}
