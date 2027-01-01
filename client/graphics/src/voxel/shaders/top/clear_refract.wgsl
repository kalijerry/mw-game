// 一层介质只折射一次。水后的透明块先折好，水面再沿自己的光路采样这张结果。
// 由实际背面深度反推整格平面。坐标在物体局部空间，结构转动时仍能识别侧面。
struct ExitRay {
    path: f32,
    dir: vec3<f32>,
}

fn solid_exit(i: Thick, dir: vec3<f32>, bent: vec3<f32>, straight: f32, slab: f32, eta: f32) -> ExitRay {
    let turn = mat3x3(space.now[0].xyz, space.now[1].xyz, space.now[2].xyz);
    let hit = i.own + (dir * turn) * straight;
    let off = abs(hit - round(hit));
    let axis = select(select(vec3(0., 0., 1.), vec3(0., 1., 0.), off.y <= off.z),
        vec3(1., 0., 0.), off.x <= min(off.y, off.z));
    let n = turn * axis;
    // 半精度记录的深度在斜视和远处误差较大，整数面不可靠就保留平板解。
    let signal = dot(off, axis);
    let gap = min(min(off.x + axis.x, off.y + axis.y), off.z + axis.z) - signal;
    let trust = smoothstep(0.01, 0.09, gap) * (1. - smoothstep(0.02, 0.09, signal));
    if trust <= 0. || abs(dot(n, i.normal)) > 0.9 { return ExitRay(slab, dir); }
    let plane = n * -sign(dot(n, dir));
    let along = -dot(plane, bent);
    if along < 0.05 { return ExitRay(slab, dir); }
    let to_edge = min(-dot(plane, dir) * straight / along, straight * 2.);
    let outgoing = refract(bent, plane, 1. / eta);
    // 内全反射时折回块内，按平行于入射面的另一面出射。只算一次反弹。
    let next = select(reflect(dir, plane), outgoing, dot(outgoing, outgoing) > 0.);
    return ExitRay(mix(slab, to_edge, trust), mix(dir, next, trust));
}

// 沿出射线与背景的等深面求交。最多再用落点深度做一次校正，遮挡、出屏或反向退回原像素。
fn solid_view(i: Thick, leave: vec3<f32>, ray: vec3<f32>, floor_at: f32, blur: f32, keep: f32) -> vec3<f32> {
    let size = vec2<f32>(textureDimensions(behind_depth));
    let own = i.clip.xy / size;
    let o = g.eye_proj * vec4(leave, 1.);
    let d = g.eye_proj * vec4(ray, 0.);
    var uv = own;
    var depth = floor_at;
    if d.w > 0.05 && o.w > 0. {
        for (var k = 0; k < 2; k++) {
            let p = o + d * clamp((depth - o.w) / d.w, 0., 400.);
            let shift = vec2(p.x, -p.y) / p.w * 0.5 + 0.5 - own;
            let room = select(own, 1. - own, shift > vec2(0.));
            let soft = shift * keep * MOST_SHIFT / (MOST_SHIFT + length(shift));
            let q = own + soft * room / (room + abs(soft) + 1e-5);
            let z = ahead_of(textureLoad(behind_depth, vec2<i32>(q * size), 0));
            if z < ahead_of(i.clip.z) { break; }
            uv = q;
            if abs(z - depth) < 0.015 * depth { break; }
            depth = z;
        }
    }
    let half_texel = 0.5 / size;
    return textureSampleLevel(behind_color, wave_sampler, clamp(uv, half_texel, 1. - half_texel),
        log2(max(blur * size.x, 1.))).rgb;
}

// 各通道只传递一次吸收率。变暗用乘法保留远层染色，变亮只加差额。
fn shifted_slab(i: Thick, s: Slab, moved: vec3<f32>) -> Slab {
    let old = textureLoad(behind_color, vec2<i32>(i.clip.xy), 0).rgb;
    return Slab(s.add + s.left * max(moved - old, vec3(0.)),
        s.left * min(moved / max(old, vec3(1e-4)), vec3(1.)));
}
