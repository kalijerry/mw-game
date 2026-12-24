// 合批的生物：一个顶点跟着关节量走到哪。各档着色器和运动通道共用，姿势要和场景层的
// push_creature 一致（voxel/creatures/tests.rs 在显卡上逐顶点核对）。
// 十个关节量分三段传：a 是第 1 到 4 个，b 是第 5 到 8 个，c 是第 9、10 个和朝向。
// `moves` 是绕 Y、X、Z 转和升降各取第几个，从 1 数，负的反着转，0 不动。

fn creature_value(code: i32, a: vec4<f32>, b: vec4<f32>, c: vec3<f32>) -> f32 {
    if code == 0 { return 0.; }
    let k = abs(code) - 1;
    var v: f32;
    if k < 4 { v = a[k]; } else if k < 8 { v = b[k - 4]; } else { v = c[k - 8]; }
    return select(v, -v, code < 0);
}

fn creature_yawed(v: vec3<f32>, yaw: f32) -> vec3<f32> {
    let s = sin(yaw);
    let k = cos(yaw);
    return vec3(k * v.x + s * v.z, v.y, k * v.z - s * v.x);
}

// 绕自己的关节转：先 Z 再 X 再 Y。方向和位置都用它。
fn creature_bent(v: vec3<f32>, moves: vec4<i32>, a: vec4<f32>, b: vec4<f32>, c: vec3<f32>) -> vec3<f32> {
    let z = creature_value(moves.z, a, b, c);
    let x = creature_value(moves.y, a, b, c);
    let p = vec3(cos(z) * v.x - sin(z) * v.y, sin(z) * v.x + cos(z) * v.y, v.z);
    let q = vec3(p.x, cos(x) * p.y - sin(x) * p.z, sin(x) * p.y + cos(x) * p.z);
    return creature_yawed(q, creature_value(moves.x, a, b, c));
}

// `feet` 是脚底和大小，`turn` 是整只的转动（四元数）。
fn creature_place(
    at: vec3<f32>, pivot: vec3<f32>, moves: vec4<i32>,
    feet: vec4<f32>, turn: vec4<f32>, a: vec4<f32>, b: vec4<f32>, c: vec3<f32>,
) -> vec3<f32> {
    var v = creature_bent(at - pivot, moves, a, b, c) + pivot;
    v.y += creature_value(moves.w, a, b, c);
    v *= feet.w;
    let t = 2. * cross(turn.xyz, v);
    return feet.xyz + v + turn.w * t + cross(turn.xyz, t);
}
