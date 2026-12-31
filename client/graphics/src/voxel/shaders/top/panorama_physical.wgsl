// 物理大气的天空全景。前面拼接 daylight.wgsl，公式与 mw-scene 的 atmosphere/physical.rs 逐项相同。
@group(0) @binding(0) var<uniform> day: Daylight;
@group(0) @binding(1) var molecule_table: texture_2d<f32>;
@group(0) @binding(2) var dust_table: texture_2d<f32>;
@group(0) @binding(3) var spread_thin: texture_2d<f32>;
@group(0) @binding(4) var spread_thick: texture_2d<f32>;

const PI = 3.14159265;
const GROUND = 6360.;
const TOP = 6460.;
const HEIGHT = 0.2;
const STEPS = 40;
const AIR_RAYLEIGH = vec3(5.802e-3, 13.558e-3, 33.1e-3);
const AIR_DUST = vec3(12.5e-3, 25.5e-3, 41e-3);
const AIR_DUST_ALBEDO = vec3(0.97, 0.84, 0.72);
const AIR_LOBES = vec2(0.76, 0.30);
const AIR_NARROW = 0.6;
const DUST_HEIGHT = 1.2;
const SPREAD_DUST = vec2(0.4, 2.4);
const OZONE = vec3(0.650e-3, 1.881e-3, 0.085e-3);

struct Out { @builtin(position) clip: vec4<f32>, @location(0) uv: vec2<f32> }

@vertex fn vs(@builtin(vertex_index) k: u32) -> Out {
    let p = vec2(f32((k << 1u) & 2u), f32(k & 2u));
    return Out(vec4(p.x * 2. - 1., 1. - p.y * 2., 0., 1.), p);
}

fn look_up(table: texture_2d<f32>, uv: vec2<f32>) -> vec3<f32> {
    let last = vec2<i32>(textureDimensions(table)) - 1;
    let at = clamp(uv, vec2(0.), vec2(1.)) * vec2<f32>(last);
    let i = min(vec2<i32>(at), last - 1);
    let f = at - vec2<f32>(i);
    let low = mix(textureLoad(table, i, 0), textureLoad(table, i + vec2(1, 0), 0), f.x);
    let high = mix(textureLoad(table, i + vec2(0, 1), 0), textureLoad(table, i + vec2(1, 1), 0), f.x);
    return mix(low, high, f.y).rgb;
}

fn through(r: f32, mu: f32) -> vec3<f32> {
    let horizon = -sqrt(max(1. - (GROUND / r) * (GROUND / r), 0.));
    let shown = clamp((mu - horizon) / 0.018 + 0.5, 0., 1.);
    let u = sqrt(clamp((mu - horizon) / (1. - horizon), 0., 1.));
    let uv = vec2(u, sqrt(max((r - GROUND) / (TOP - GROUND), 0.)));
    return look_up(molecule_table, uv) * exp(-day.air.z * look_up(dust_table, uv)) * shown;
}

fn many(mu: f32, v: f32) -> vec3<f32> {
    let uv = vec2(mu * 0.5 + 0.5, v);
    let t = (day.air.z - SPREAD_DUST.x) / (SPREAD_DUST.y - SPREAD_DUST.x);
    return max(mix(look_up(spread_thin, uv), look_up(spread_thick, uv), t), vec3(0.));
}

fn dust_lobe(c: f32, g: f32) -> f32 {
    return (1. - g * g) / (4. * PI * pow(max(1. + g * g - 2. * g * c, 1e-4), 1.5));
}

fn dust_phase(c: f32) -> f32 {
    return AIR_NARROW * dust_lobe(c, AIR_LOBES.x) + (1. - AIR_NARROW) * dust_lobe(c, AIR_LOBES.y);
}

@fragment fn fs(i: Out) -> @location(0) vec4<f32> {
    let around = (i.uv.x - 0.5) * 2. * PI;
    let up = i.uv.y * i.uv.y * PI * 0.5;
    let dir = vec3(cos(around) * cos(up), sin(up), sin(around) * cos(up));
    let at = vec3(0., GROUND + HEIGHT, 0.);
    let inside = at.y * at.y * (dir.y * dir.y - 1.) + TOP * TOP;
    let step = (sqrt(inside) - at.y * dir.y) / f32(STEPS);
    let c = vec2(dot(dir, day.sun.xyz), dot(dir, day.moon.xyz));
    let rayleigh = 3. / (16. * PI) * (1. + c * c);
    let mie = vec2(dust_phase(c.x), dust_phase(c.y));
    var sum = vec3(0.);
    var left = vec3(1.);
    for (var k = 0; k < STEPS; k++) {
        let p = at + dir * ((f32(k) + 0.5) * step);
        let r = length(p);
        let h = r - GROUND;
        let thin = AIR_RAYLEIGH * exp(-h / 8.);
        let dusty = AIR_DUST * (day.air.z * exp(-h / DUST_HEIGHT));
        let loss = thin + dusty / AIR_DUST_ALBEDO + OZONE * max(1. - abs(h - 25.) / 15., 0.);
        let fade = exp(-loss * step);
        let gain = left * (1. - fade) / max(loss, vec3(1e-7));
        let mu = vec2(dot(day.sun.xyz, p), dot(day.moon.xyz, p)) / r;
        let v = sqrt(max(h / (TOP - GROUND), 0.));
        let all = thin + dusty;
        sum += gain * day.sun_light.rgb * ((thin * rayleigh.x + dusty * mie.x) * through(r, mu.x) + all * many(mu.x, v));
        sum += gain * day.moon_light.rgb * ((thin * rayleigh.y + dusty * mie.y) * through(r, mu.y) + all * many(mu.y, v));
        left *= fade;
    }
    return vec4(sum * PI + day.night.rgb, 1.);
}
