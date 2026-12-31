// 灯影里的生物和机器部件。掉落物和玩家的顶点已是世界坐标，直接用 lamp_shadow_vs。
// 绑定和片元规则见 lamps.wgsl。
fn lamp_caster(i: In, at: vec3<f32>) -> LampCaster {
    let flags = i.a.w >> 2u;
    var o: LampCaster;
    o.apart = at - casting.at.xyz;
    o.clip = select(casting.faces * vec4(o.apart, 1.), vec4(2., 2., 2., 1.), (flags & EMISSIVE) != 0u);
    o.uv = vec2(f32(i.a.y), f32(i.a.z));
    if (flags & FINE_UV) != 0u { o.uv /= 32.; }
    o.tile = i.l.x | (i.l.y << 8u);
    return o;
}

@vertex fn lamp_creature_vs(i: In, j: Joint, m: Creature) -> LampCaster {
    return lamp_caster(creature_worn(i, j, m), creature_at(i, j, m));
}

@vertex fn lamp_part_vs(i: In, m: Part) -> LampCaster {
    return lamp_caster(i, part_place(m, i.pos));
}
