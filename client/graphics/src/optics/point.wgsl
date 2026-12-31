// 点扩散：把一部分亮部挪到周围，叠加量是 k×(模糊 − 原亮点)，整幅总和约为 0。

// 半分辨率上的原亮点。取放大时会碰到的整片像素里最暗的值：
// 这样减掉的光不会超过任何一个像素本来有的。代价是细过几个像素的光点不扩散。
@fragment fn floor_of(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let size = vec2<i32>(textureDimensions(src));
    let ratio = vec2<f32>(size) * p.xy;
    let i = floor(pos.xy);
    let first = vec2<i32>(floor((i - 0.5) * ratio));
    let last = vec2<i32>(ceil((i + 1.5) * ratio));
    var low = vec3<f32>(60000.0);
    for (var y = first.y; y < last.y; y++) {
        for (var x = first.x; x < last.x; x++) {
            let at = clamp(vec2<i32>(x, y), vec2<i32>(0), size - 1);
            low = min(low, clean(textureLoad(src, at, 0).rgb));
        }
    }
    return vec4<f32>(bright_part(low, exposure()), 1.0);
}

@group(0) @binding(7) var sharp: texture_2d<f32>;

@fragment fn moved(in: Screen) -> @location(0) vec4<f32> {
    let was = textureLoad(sharp, vec2<i32>(in.pos.xy), 0).rgb;
    let k = min(0.09 * u.b.w, 0.5);
    return vec4<f32>(k * (tent(in.uv, 0.0) - was), 0.0);
}
