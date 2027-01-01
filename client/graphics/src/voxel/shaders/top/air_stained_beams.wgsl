// 只给直射日光染色，环境光和阴天的远处漏光不变。玻璃图与近阴影图同投影。
// 半分辨率步进已有交错抖动与按深度重建，每步只查一个像素。
fn stained_beam(world: vec3<f32>, extinction: f32) -> vec3<f32> {
    let l = g.light_vp * vec4(world, 1.);
    let edge = max(abs(l.x), abs(l.y));
    if edge >= 1. || l.z < 0. || l.z > 1. { return vec3(1.); }
    let uv = vec2(l.x, -l.y) * 0.5 + 0.5;
    let kept = stain_at(vec2<i32>(uv * f32(STAIN_EDGE)), l.z);
    let peak = max(kept.r, max(kept.g, kept.b));
    let low = min(kept.r, min(kept.g, kept.b));
    let chroma = peak - low;
    if chroma <= 0.03 { return vec3(1.); }
    // 无色玻璃和冰不出彩光。强调透射色，边缘与染色地面一同渐隐。
    // 将薄雾里很弱的彩色散射单独显出。浓雾按消光限制每格增加的散射，不放大雨幕。
    // 只增强颜色差，每格附加的方向散射不超过入射光的 1.2%。
    let contrast = min(32., 0.012 / max(extinction, 1e-5)) * (1. - day.cloud.w);
    let tint = kept * kept / peak + contrast * (kept - low);
    return mix(vec3(1.), tint, smoothstep(0.03, 0.15, chroma) * (1. - smoothstep(0.85, 1., edge)));
}
