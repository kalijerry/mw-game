//! 按面板厂存档准备一次冻结的世界，网格和动态部件由每个变体共用。

use super::station::PERIOD;
use super::{Plan, Station, CHUNKS};
use crate::voxel_shot::{stage::Stage, vista::settle_scene};
use crate::voxel_view as view;
use glam::Vec3;
use mw_graphics::voxel::pack::Tier;
use mw_graphics::{Quality, Renderer};
use mw_scene::scene::Cube;
use mw_scene::voxel::mood::Mood;
use mw_stream::{LodRing, StreamConfig};

pub(super) fn open(
    gpu: &mut Renderer,
    plan: &Plan,
    station: &Station,
) -> Result<Vec<Cube>, String> {
    let cfg = StreamConfig {
        radius_h: CHUNKS.0,
        radius_v: CHUNKS.1,
        lod: vec![LodRing { from: 12, step: 2 }, LodRing { from: 22, step: 4 }],
        ..StreamConfig::default()
    };
    let (models, problems) = crate::voxel_pack::models();
    if !problems.is_empty() {
        return Err(problems.join("\n"));
    }
    let mut stage = Stage::open_saved(&models, &plan.campus, cfg)?;
    let eye = Vec3::from(station.at.eye);
    stage.hover(eye)?;
    let game = stage.game();
    game.set_bushy_leaves(crate::voxel_app::BUSHY_CHUNKS);
    game.set_ground_cover(mw_stream::cover_rings(9));
    for message in view::enable(gpu, &game.tile_blocks(), &game.tile_names(), Tier::Top)? {
        eprintln!("{message}");
    }
    let (voxel, _) = gpu.voxels().ok_or("没有区块渲染器")?;
    if voxel.tier() != Tier::Top {
        return Err(format!(
            "最高档未启用：{}",
            voxel.fallback().unwrap_or("未知原因")
        ));
    }
    crate::top_effects::reset(gpu);
    view::fit_fog(gpu, CHUNKS.0);
    stage.sky(station.at.hours, station.at.weather)?;
    settle_scene(&mut stage, gpu)?;
    if stage.arrived() == 0 {
        return Err("机位没有加载到区块".into());
    }
    let game = stage.game();
    let turns = if station.walking() { PERIOD } else { 1 };
    for index in 0..turns {
        let eye = station.frame(index as i32, &[]).eye;
        let eye_cell = mw_player::cell_at(eye);
        let cell = mw_world::BlockPos::new(eye_cell.x, eye_cell.y, eye_cell.z);
        match game.block(cell) {
            Some(mw_world::AIR) => {}
            Some(_) => return Err(format!("镜头经过已占用的体素：{cell:?}")),
            None => return Err(format!("镜头所在的区块未加载：{:?}", cell.chunk())),
        }
    }
    crate::top_effects::ready(gpu, game);
    let mut weather = view::WeatherView::default();
    weather.update(gpu, game, eye.as_dvec3(), 0.);
    if let Some((voxels, _)) = gpu.voxels() {
        voxels.set_cloud_clock(station.at.clouds, true);
        if let Some(sky) = voxels.sky_override.as_mut() {
            let [dust, heaps, veils] = station.at.mood;
            sky.mood = Mood {
                dust,
                heaps,
                veils,
                moon: station.at.moon,
            };
        }
    }
    gpu.time_of_day = station.at.hours / 24.;
    gpu.set_quality(Quality {
        scale: plan.scale,
        temporal: plan.scale < 1.,
        ..Quality::default()
    });
    view::set_submerged(gpu, game, eye.as_dvec3());
    view::set_spectacles(gpu, game, 0.);
    let cubes = crate::voxel_shot::vista::carts(game);
    crate::moving::Moving::default().draw(gpu, game, &[], &station.frame(0, &cubes));
    // 存档不再推进，后续只移动镜头。网格和灯从这一份已稳定的世界复用。
    Ok(cubes)
}
