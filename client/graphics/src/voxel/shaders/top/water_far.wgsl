// 加载范围之外的海：远景通道先画好透过水面看见的颜色，把 a 写成负数做记号，
// 这里再用近处水面的同一套画法补上波纹和倒影，两边才接得上。
struct FarWater {
    @location(0) color: vec4<f32>,
    @location(1) light: vec4<f32>,
    @builtin(frag_depth) depth: f32,
}

@fragment fn far_water_fs(@builtin(position) at: vec4<f32>) -> FarWater {
    let p = vec2<i32>(at.xy);
    let below = textureLoad(behind_color, p, 0);
    let depth = textureLoad(behind_depth, p, 0);
    if below.a > -0.5 { discard; }
    var to = from_eye(at.xy / vec2<f32>(textureDimensions(behind_color)), depth);
    if to.y > -0.05 { discard; }
    // 远海继续用定高交点压住深度量化；其它水面使用自己的命中位置。
    let drop = planar.seas.corner.z - g.eye_time.y;
    if drop <= -0.05 && abs(to.y - drop) < 0.25 { to *= drop / to.y; }
    var i: Water;
    i.clip = vec4(at.xy, depth, 1.);
    i.world = g.eye_time.xyz + to;
    i.near = to;
    i.light = vec2(1., 0.);
    i.facing = vec3(0., 1., 0.);
    i.wet = 1u;
    i.flow = vec2(0.);
    let seen = water_seen(i, clamp(-below.a - 1., 0., 1.), vec4(below.rgb, 1.));
    // 深度近一丝：挡在前面的玻璃看深度变没变，来认这里有没有画过水。
    return FarWater(seen.color, seen.light, bitcast<f32>(bitcast<u32>(depth) - 1u));
}
