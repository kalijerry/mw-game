//! 载具贴着地面时的抓地力：统一走 [`mw_physics::contact`] 的库仑接触，不另设减速度。

use glam::{DVec3, Vec3};
use mw_physics::contact::{default_material_pair, solve_contact, ContactInput};
use mw_physics::{MaterialDef, MaterialId, PhysicsRegistry};
use mw_player::collide::Aabb;
use mw_player::{cell_at, Medium, VoxelView};

/// 贴着地面的那一面用什么材质。
pub(crate) struct Sole {
    pub id: &'static str,
    pub def: MaterialDef,
}

/// 身体压着的那格地面：先看正中，悬在边上时看四角。
pub(crate) fn under<V: VoxelView + ?Sized>(v: &V, body: &Aabb) -> Option<MaterialId> {
    let y = body.min.y - 0.05;
    let mid = (body.min + body.max) * 0.5;
    let spots = [
        (mid.x, mid.z),
        (body.min.x, body.min.z),
        (body.max.x, body.min.z),
        (body.min.x, body.max.z),
        (body.max.x, body.max.z),
    ];
    spots
        .into_iter()
        .map(|(x, z)| cell_at(DVec3::new(x, y, z)))
        .find(|&c| v.medium(c) == Medium::Solid)
        .map(|c| v.material(c))
}

/// 地面在一步里改掉多少水平速度。`slip` 是接触面相对想要的速度还差多少，`load` 是每单位质量的支持力。
pub(crate) fn grip<V: VoxelView + ?Sized>(
    v: &V,
    physics: &PhysicsRegistry,
    body: &Aabb,
    sole: &Sole,
    slip: Vec3,
    load: f32,
    dt: f32,
) -> Vec3 {
    let Some(ground) = under(v, body).filter(|_| load > 0.0) else {
        return Vec3::ZERO;
    };
    let id = MaterialId(sole.id.to_owned());
    let effective = match physics.pair_override(&id, &ground) {
        Some(pair) => pair.effective,
        None => default_material_pair(sole.def, physics.material_or_default(&ground))
            .unwrap_or(sole.def),
    };
    let input = ContactInput {
        contacting: true,
        mass: 1.0,
        dt,
        normal_local: Vec3::Y.to_array(),
        normal_load: load,
        rel_vel_local: slip.with_y(0.0).to_array(),
        external_tangent_impulse: [0.0; 3],
        material_a: id,
        material_b: ground,
        effective,
    };
    solve_contact(&input).map_or(Vec3::ZERO, |r| Vec3::from(r.friction_impulse))
}
