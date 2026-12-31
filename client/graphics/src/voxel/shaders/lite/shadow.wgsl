// 轻量画法近处的太阳影子：几个点转着取，每点由采样器再混四格。远处的见 sun_far.wgsl。

// 边缘抹开多少个纹素。
const LITE_SOFT = 1.6;

fn near_sun(s: vec3<f32>) -> f32 {
    // 有时域累积时每帧换角度，没有时每个像素固定，不会闪。
    let p = lite_pixel + 5.588238 * f32(g.origin.w);
    let turn = 6.2831853 * fract(52.9829189 * fract(dot(p, vec2(0.06711056, 0.00583715))));
    let count = f32(LITE_SHADOW_TAPS);
    var lit = 0.;
    for (var k = 0; k < LITE_SHADOW_TAPS; k++) {
        let a = f32(k) * 2.399963 + select(0., turn, g.origin.w != 0);
        let at = vec2(cos(a), sin(a)) * sqrt((f32(k) + 0.5) / count) * LITE_SOFT * g.shadow.y;
        lit += textureSampleCompareLevel(shadow_map, shadow_cmp, s.xy + at, s.z);
    }
    return lit / count;
}

// 合批的生物和别的模型一样往近处阴影图里投影子。
@vertex fn creature_shadow_vs(i: In, j: Joint, m: Creature) -> @builtin(position) vec4<f32> {
    return g.light_vp * vec4(creature_at(i, j, m), 1.);
}
