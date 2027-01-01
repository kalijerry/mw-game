//! 从 `vista` 拆出：`shoot`、`carts`、`carts`。

use super::*;

/// 在 `world` 里按机位 `at` 拍一张到 `path`，区块以机位为中心加载。
/// `fly` 表示机位不是景观自带的，这种画面不能当验收序列导出。
#[cfg_attr(not(feature = "reconstruction"), allow(unused_variables))]
pub fn shoot(
    path: &Path,
    world: World<'_>,
    at: &VistaView,
    fly: bool,
    compat: bool,
    tier: Tier,
) -> Result<(), String> {
    let size = size()?;
    let steps = std::env::var("MW_STEPS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    #[cfg(feature = "reconstruction")]
    let export = match world {
        World::Saved(dir) => pairs::request(dir, at, fly, tier, steps)?,
        World::New(_) => None,
    };
    let method = std::env::var("MW_UPSCALE")
        .ok()
        .map(|request| quality::device_method(&request))
        .transpose()?
        .unwrap_or_default();
    let mut gpu = Renderer::offscreen_with_method(size, compat, method)?;
    if let Some(tracing) = tracing() {
        gpu.set_tracing(tracing);
    }
    if let Some(detail) = global_light() {
        crate::global_light::fix(detail);
    }
    gpu.set_glow(std::env::var_os("MW_GLOW").is_some())?;
    crate::air::apply(&mut gpu);
    gpu.set_depth_blur(super::super::depth_blur());
    super::super::optics::apply(&mut gpu)?;
    let cfg = StreamConfig {
        radius_h: at.chunks.0,
        radius_v: at.chunks.1,
        lod: vec![LodRing { from: 12, step: 2 }, LodRing { from: 22, step: 4 }],
        ..StreamConfig::default()
    };
    let (models, problems) = crate::voxel_pack::models();
    #[cfg(feature = "reconstruction")]
    if export.is_some() && !problems.is_empty() {
        return Err(problems.join("\n"));
    }
    problems.iter().for_each(|p| eprintln!("{p}"));
    let mut stage = match world {
        World::Saved(dir) => Stage::open_saved(&models, dir, cfg)?,
        World::New(seed) => Stage::open(&models, seed, cfg)?,
    };
    let game = stage.game();
    game.set_bushy_leaves(crate::voxel_app::BUSHY_CHUNKS);
    game.set_ground_cover(crate::voxel_app::cover_from_env());
    stage.hover(Vec3::from(at.eye))?;
    let game = stage.game();
    let enable = view::enable;
    #[cfg(feature = "reconstruction")]
    let enable = if export.is_some() {
        pairs::enable
    } else {
        enable
    };
    for line in enable(&mut gpu, &game.tile_blocks(), &game.tile_names(), tier)? {
        eprintln!("{line}");
    }
    super::super::items::apply(&mut gpu, tier)?;
    view::fit_fog(&mut gpu, at.chunks.0);
    load(&mut stage, &mut gpu, at)?;
    if super::super::mirror::build(stage.game(), at)? {
        load(&mut stage, &mut gpu, at)?;
    }
    let game = stage.game();
    // 最高档的远景在后台线程算，等它到了再拍。它按线程记着，连拍几处时先丢掉上一处的。
    crate::top_effects::reset(&mut gpu);
    crate::top_effects::ready(&mut gpu, game);
    let eye = Vec3::from(at.eye);
    let mut weather = view::WeatherView::default();
    for _ in 0..RAIN_WARM {
        weather.update(&mut gpu, game, eye.as_dvec3(), 0.);
    }
    if let Some((voxels, _)) = gpu.voxels() {
        // 哪一片云在头顶是机位的一部分，不随存档走过的时间变。
        let clouds = std::env::var("MW_CLOUDS").ok().and_then(|v| v.parse().ok());
        voxels.set_cloud_clock(clouds.unwrap_or(at.clouds), true);
        if let Some(sky) = voxels.sky_override.as_mut() {
            let [dust, heaps, veils] = super::take::mood().unwrap_or(at.mood);
            sky.mood = Mood {
                dust,
                heaps,
                veils,
                moon: at.moon,
            };
        }
    }
    view::set_submerged(&mut gpu, game, eye.as_dvec3());
    view::set_spectacles(&mut gpu, game, 0.);
    if at.dry {
        if let Some((voxels, _)) = gpu.voxels() {
            voxels.set_rain(0., &RainCover::default(), 0.);
        }
    }
    if let Some(film) = film::Film::from_env(game)? {
        let quality = match std::env::var("MW_UPSCALE") {
            Ok(text) => quality(&text)?,
            Err(_) => Quality::default(),
        };
        let shot = Shot::new(&mut gpu, size, quality);
        let parts = (&mut gpu, &mut stage, &mut weather);
        return film.shoot(parts, at, shot, path);
    }
    let cubes = carts(game);
    // 机器造型、掉落物和生物也定格在这一刻。
    let last = camera(at, &cubes, (0., 0.));
    crate::moving::Moving::default().draw(&mut gpu, game, &[], &last);
    super::super::cast::show(&mut gpu, game, at, 0.);
    #[cfg(feature = "reconstruction")]
    if let Some(export) = export {
        return export.run(&mut gpu, &cubes, size);
    }
    let mut shoot = |quality: Quality, tag: &str| {
        let shot = Shot::new(&mut gpu, size, quality);
        take(&mut gpu, (at, &cubes), shot, steps, &tagged(path, tag))
    };
    match std::env::var("MW_UPSCALE") {
        Ok(list) if list.contains(',') => list
            .split(',')
            .try_for_each(|t| shoot(quality(t)?, &format!("-{}", t.replace(':', "-")))),
        Ok(one) => shoot(quality(&one)?, ""),
        Err(_) => shoot(Quality::default(), ""),
    }
}

/// 厂房里正在跑的搬运车、铁路上的列车和蜂巢边的蜜蜂，照定格那一刻的位置画。
#[cfg(feature = "factory")]
pub(in crate::voxel_shot) fn carts(game: &mut VoxelGame) -> Vec<Cube> {
    let mut cubes = crate::cart_cubes::cart_cubes(&game.carts());
    cubes.extend(crate::train_cubes::train_cubes(&game.trains()));
    cubes.extend(crate::bee_cubes::nearby_bees(game));
    cubes
}

#[cfg(not(feature = "factory"))]
pub(in crate::voxel_shot) fn carts(game: &mut VoxelGame) -> Vec<Cube> {
    crate::bee_cubes::nearby_bees(game)
}
