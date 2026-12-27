//! 超平坦地面上的场景。坐标以出生点为原点，`-z` 是北，也就是进场时面朝的方向。

mod catalyst;
mod datacenter;
mod highbay;
mod plants;
mod vehicles;
mod voyage;
pub(crate) use catalyst::catalyst;
pub(crate) use datacenter::datacenter;
pub(crate) use highbay::highbay;
pub(crate) use plants::*;
pub(crate) use vehicles::vehicles;
pub(crate) use voyage::voyage;

/// 双塔天桥进场站位：南面空地。
pub(crate) const SKY_TOWERS_STAND: [i32; 2] = [-52, 120];

/// 双塔天桥。进场站在南面空地上抬头看，往前走进左边的塔就是升降台。
pub(crate) fn sky_towers(scene: &mut mw_network::authority::Scene<'_>) -> anyhow::Result<()> {
    mw_showcase::sky_towers::stage_at(scene, crate::hosted::origin())?;
    Ok(())
}
