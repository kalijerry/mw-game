//! 从 `dataset` 拆出：`run`。

use super::*;

pub fn run(out: &Path, tier: Tier) -> Result<(), String> {
    let number = |k: &str, d: u64| {
        std::env::var(k)
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(d)
    };
    let seed = number("MW_SEED", 1);
    let spots = number("MW_DATASET_SPOTS", 4);
    let frames = number("MW_STEPS", 24) as u32;
    let size = std::env::var("MW_SIZE").unwrap_or_else(|_| "640x360".into());
    let display = size
        .split_once('x')
        .and_then(|(w, h)| Some([w.parse().ok()?, h.parse().ok()?]))
        .ok_or("MW_SIZE 的格式应为 宽x高")?;
    let mut dice = Dice(seed);
    let (models, _) = crate::voxel_pack::models();
    let cfg = StreamConfig {
        radius_h: RADIUS,
        radius_v: 5,
        lod: vec![],
        ..StreamConfig::default()
    };
    for spot in 0..spots {
        // 每处一个新世界（世界和种子一一对应），画面缓存也跟着换新的。
        let mut gpu = Renderer::offscreen(display, false)?;
        gpu.set_glow(true)?;
        let mut world = Stage::open(&models, (seed * 100 + spot) as i64, cfg.clone(), false)?;
        let game = world.game();
        game.set_bushy_leaves(crate::voxel_app::BUSHY_CHUNKS);
        game.set_ground_cover(crate::voxel_app::cover_from_env());
        for line in view::enable(&mut gpu, &game.tile_blocks(), &game.tile_names(), tier)? {
            eprintln!("{line}");
        }
        view::fit_fog(&mut gpu, RADIUS);
        // 多数处要落在陆地上，水面只留少量。
        let water_ok = dice.next() < 0.2;
        let (mut x, mut z) = (0., 0.);
        for _ in 0..6 {
            x = dice.range(-SPREAD, SPREAD).floor() + 0.5;
            z = dice.range(-SPREAD, SPREAD).floor() + 0.5;
            world.hover(Vec3::new(x, 90., z))?;
            world.settle(&mut gpu);
            let game = world.game();
            let feet = Vec3::new(x, ground(game, x, z) - 1., z);
            let cell = mw_player::cell_at(feet.as_dvec3()).to_array();
            if water_ok || game.liquid_top(cell).is_none() {
                break;
            }
        }
        let kind = dice.pick(&STAGES);
        let built = kind != "land";
        let stand = Vec3::new(x, ground(world.game(), x, z), z);
        world.hover(stand)?;
        let facing = dice.range(-180., 180.);
        world.game().player_mut().look.yaw = facing.to_radians();
        world.settle(&mut gpu);
        if built {
            dress(&mut world, kind)?;
            world.settle(&mut gpu);
        }
        let hours = match dice.next() {
            n if n < 0.45 => dice.range(8., 16.),
            n if n < 0.7 => dice.pick(&[5.5, 17.]) + dice.range(0., 2.),
            _ => dice.range(20., 28.) % 24.,
        };
        let weather = dice.pick(&["clear", "clear", "clear", "rain", "rain", "thunder"]);
        world.sky(hours, weather)?;
        world.settle(&mut gpu);
        let game = world.game();
        // 穿墙或钻地的机位换一条。
        let mut path = Path3::pick(&mut dice, stand, facing, built);
        for _ in 0..24 {
            // 镜头和前方一小段都要露天，免得整屏贴着一面墙。
            if (0..frames).all(|i| {
                let f = path.frame(i);
                open(game, f.eye.as_vec3()) && open(game, f.eye.as_vec3() + f.forward * 2.)
            }) {
                break;
            }
            path = Path3::pick(&mut dice, stand, facing, built);
        }
        let weather_view = RefCell::new(view::WeatherView::default());
        for _ in 0..8 {
            weather_view
                .borrow_mut()
                .update(&mut gpu, game, path.eye.as_dvec3(), 0.);
        }
        view::set_submerged(&mut gpu, game, path.eye.as_dvec3());
        crate::top_effects::reset(&mut gpu);
        crate::top_effects::ready(&mut gpu, game);
        crate::moving::Moving::default().draw(&mut gpu, game, &[], &path.frame(0));
        eprintln!("第 {spot} 处 {kind} {weather} {hours:.1} 时，{}", path.name);
        let clip = WorldClip {
            scene: kind,
            path: path.name,
            seed: seed * 100 + spot,
            settings: Settings {
                display,
                frames,
                grid: 2,
            },
        };
        export_world(
            &mut gpu,
            out,
            clip,
            |i| path.frame(i),
            |gpu, _| {
                weather_view
                    .borrow_mut()
                    .update(gpu, game, path.eye.as_dvec3(), 0.);
                Ok(())
            },
        )?;
    }
    Ok(())
}
