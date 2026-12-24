//! 从 `vista` 拆出：`shoot`、`carts`、`carts`。

use super::*;

/// 在 `world` 里按机位 `at` 拍一张到 `path`；`fly` 先把玩家送到机位，区块以那里为中心加载。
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
    let mut gpu = Renderer::offscreen(size, compat)?;
    if let Some(tracing) = tracing() {
        gpu.set_tracing(tracing);
    }
    if let Some(detail) = global_light() {
        crate::global_light::fix(detail);
    }
    gpu.set_glow(std::env::var_os("MW_GLOW").is_some())?;
    gpu.set_depth_blur(super::super::depth_blur());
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
    // 要世界自己往下走的拍法（录像、等火箭和搬运车、导出序列）还开旧单机。
    // 视距超过本机上限的景观也先走旧单机，否则远处缺区块。
    let live = ["MW_FILM", "MW_CARTS", "MW_LIFTOFF"]
        .iter()
        .any(|k| std::env::var_os(k).is_some())
        || at.chunks.0 > i32::from(mw_net_glue::MAX_OWNER_VIEW[0]);
    #[cfg(feature = "reconstruction")]
    let live = live || export.is_some();
    let mut stage = match world {
        World::Saved(dir) => Stage::open_saved(&models, dir, cfg, live)?,
        World::New(seed) => Stage::open(&models, seed, cfg, live)?,
    };
    let game = stage.game();
    game.set_bushy_leaves(crate::voxel_app::BUSHY_CHUNKS);
    game.set_ground_cover(crate::voxel_app::cover_from_env());
    if live {
        // 只读：不让截图把推进过的时刻写回存档。
        game.set_manual_autosave(true);
        game.set_time_frozen(true);
    }
    if fly || !live {
        stage.hover(Vec3::from(at.eye))?;
    }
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
            let [dust, heaps, veils] = at.mood;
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
    let wanted = std::env::var("MW_CARTS").ok();
    let wanted = wanted.and_then(|v| v.parse().ok()).unwrap_or(0);
    for _ in 0..3_600 {
        if carts(game).len() >= wanted * PER_CART {
            break;
        }
        let mut out = game.frame(&FrameInput::default(), 1. / 60.);
        view::upload(&mut gpu, game, &mut out);
    }
    #[cfg(feature = "factory")]
    liftoff::wait(game, &mut gpu);
    if let Some(film) = film::Film::from_env(game)? {
        let quality = match std::env::var("MW_UPSCALE") {
            Ok(text) => quality(&text)?,
            Err(_) => Quality::default(),
        };
        let shot = Shot::new(&mut gpu, size, quality);
        let parts = (&mut gpu, game, &mut weather);
        return film.shoot(parts, at, shot, path);
    }
    let cubes = carts(game);
    // 机器造型、掉落物和生物也定格在这一刻。
    let last = camera(at, &cubes, (0., 0.));
    crate::moving::Moving::default().draw(&mut gpu, game, &[], &last);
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

/// 厂房里正在跑的搬运车，照定格那一刻的位置画。
#[cfg(feature = "factory")]
pub(super) fn carts(game: &VoxelGame) -> Vec<Cube> {
    crate::cart_cubes::cart_cubes(&game.carts())
}

#[cfg(not(feature = "factory"))]
pub(super) fn carts(_: &VoxelGame) -> Vec<Cube> {
    Vec::new()
}
