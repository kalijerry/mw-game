// 合批的生物，各档共用：把实例和关节换成普通的方块顶点，后面的受光、贴图和雾都走同一条路。
// 布局见 voxel/creatures.rs。
struct Creature {
    @location(3) feet: vec4<f32>,
    @location(4) turn: vec4<f32>,
    @location(5) joints_a: vec4<f32>,
    @location(6) joints_b: vec4<f32>,
    @location(7) joints_c: vec3<f32>,
    @location(8) worn: vec4<u32>, // 方块光、天光、受击级别
}
struct Joint {
    @location(9) pivot: vec3<f32>,
    @location(10) moves: vec4<i32>,
}

fn creature_at(i: In, j: Joint, m: Creature) -> vec3<f32> {
    return creature_place(i.pos, j.pivot, j.moves, m.feet, m.turn, m.joints_a, m.joints_b, m.joints_c);
}

// 方向换成最近的法线编号，同 vertex.rs 的 turned_normal：明暗要和逐顶点拼的模型一样分档。
fn turned_code(n: vec3<f32>) -> u32 {
    let k = abs(n) > vec3(0.9995);
    if k.x { return select(1u, 0u, n.x > 0.); }
    if k.y { return select(3u, 2u, n.y > 0.); }
    if k.z { return select(5u, 4u, n.z > 0.); }
    let step = u32(round(fract(atan2(n.z, n.x) / 6.2831853) * 30.)) % 30u;
    // 竖直的面正好落在两圈的分界上，往上让一点，不随算式的零头来回跳。
    let ring = u32((asin(clamp(n.y, -1., 1.)) / 3.14159265 + 0.5) * 8. + 0.001);
    return 8u + min(ring, 7u) * 30u + step;
}

// 换上这一只的朝向、光照和受击变红。明暗按歪倒之前的朝向算。
fn creature_worn(i: In, j: Joint, m: Creature) -> In {
    var o = i;
    let n = creature_bent(normal_of(i.a.x), j.moves, m.joints_a, m.joints_b, m.joints_c);
    o.a.x = turned_code(normalize(creature_yawed(n, m.joints_c.z)));
    // 受击：标志 16，级别减一放在遮蔽的两位里，见 vertex.rs 的 apply_hurt。
    if m.worn.z > 0u { o.a.w = (i.a.w & 0xfcu) | (16u << 2u) | (m.worn.z - 1u); }
    let glows = ((i.a.w >> 2u) & 4u) != 0u;
    o.l = vec4(i.l.xy, select(m.worn.x, 255u, glows), m.worn.y);
    return o;
}

@vertex fn creature_vs(i: In, j: Joint, m: Creature) -> Out {
    let o = creature_worn(i, j, m);
    return outward(o, creature_at(i, j, m), normal_of(o.a.x));
}
