// 合批的生物在分层画法里的两步：写几何贴图，投太阳影子。
@vertex fn creature_solid_vs(i: In, j: Joint, m: Creature) -> Solid {
    let o = creature_worn(i, j, m);
    return surface_of(o, creature_at(i, j, m), normal_of(o.a.x));
}

@vertex fn creature_shadow_vs(i: In, j: Joint, m: Creature) -> Caster {
    let at = creature_at(i, j, m);
    return caster_at(creature_worn(i, j, m), at, at, false);
}
