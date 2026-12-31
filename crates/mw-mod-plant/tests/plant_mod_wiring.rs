//! 模组层联动测试：过道搬运、瓶颈诊断、工艺窗口与未载入区块、存档校验、步长无关性与远坐标隔离。

mod plant_kit;

use mw_mod_plant::{Cause, Crew, PlantSite, Stall, WINDOW_TICKS};
use mw_plant_line::Res;
use mw_process_window::{Goal, Settings, Window};
use mw_world::{put_coord, put_pos, BlockId, BlockPos, Coord, WorldEvent};
use plant_kit::{
    catalog, Grid, Io, DOOR_OPEN, DOOR_SHUT, FILTER, IN, LIBRARY, OUT, POWER, TERMINAL, TOOL, WALL,
};

const CRATE: BlockId = BlockId(50);
const FAR_POS: BlockPos = BlockPos::new(1_000_000_000_000, 0, 1_000_000_000_000);
const FAR_NEG: BlockPos = BlockPos::new(-1_000_000_000_000, 0, -1_000_000_000_000);

fn at(origin: BlockPos, dx: Coord, dy: Coord, dz: Coord) -> BlockPos {
    BlockPos::new(origin.x + dx, origin.y + dy, origin.z + dz)
}

fn windowed_catalog() -> mw_mod_plant::Catalog {
    let mut kit = catalog();
    for device in &mut kit.devices {
        (device.graded, device.window, device.scrap) = (false, true, Some(30));
    }
    kit
}

fn centre() -> Settings {
    Settings(Window::of("etcher#1").0)
}

fn io_with(stock: u64, blocked: bool) -> Io {
    Io {
        stock,
        blocked,
        ..Io::default()
    }
}

fn crew_of(engineer: bool, inspector: bool, dispatcher: bool) -> Crew {
    Crew {
        engineer,
        inspector,
        dispatcher,
    }
}

/// 在任意 64 位原点建造带西中进料口、可选工艺库的 5×3×5 厂房。
fn build_at(world: &mut Grid, site: &mut PlantSite, origin: BlockPos, with_library: bool) {
    for x in -1..=5 {
        for y in -1..=3 {
            for z in -1..=5 {
                if x == -1 || x == 5 || y == -1 || y == 3 || z == -1 || z == 5 {
                    world.0.insert(at(origin, x, y, z), WALL);
                }
            }
        }
    }
    for (dx, dy, dz, block) in [
        (2, -1, 2, FILTER),
        (-1, 0, 2, IN),
        (5, 0, 0, OUT),
        (-1, 0, 4, POWER),
        (5, 0, 2, DOOR_SHUT),
        (2, 0, 1, TOOL),
        (2, 0, 3, TOOL),
    ] {
        world.set(site, at(origin, dx, dy, dz), block);
    }
    if with_library {
        world.set(site, at(origin, 2, 0, 2), LIBRARY);
    }
    world.set(site, origin, TERMINAL);
}

fn new_site(origin: BlockPos, with_library: bool) -> (Grid, PlantSite) {
    let (mut world, mut site) = (Grid::default(), PlantSite::new(windowed_catalog()));
    build_at(&mut world, &mut site, origin, with_library);
    (world, site)
}

fn step_ms(world: &Grid, site: &mut PlantSite, io: &mut Io, total_ms: u64, dt_ms: u64) {
    for _ in 0..(total_ms / dt_ms) {
        site.recheck(world);
        site.run(dt_ms, |_| 20, io);
    }
}

fn v8_payload(
    formed_tag: u8,
    run_range: (Coord, Coord),
    trip: Option<(u64, u64, u64, u8)>,
    crew: u8,
    goal: u8,
) -> Vec<u8> {
    let o = BlockPos::new(0, 0, 0);
    let mut out = vec![8, 1, 0, 0, 0];
    put_pos(&mut out, o);
    out.extend([0; 8]);
    out.push(formed_tag);
    if formed_tag == 1 {
        out.extend([1, 0, 0, 0]);
        for v in [0, 0, run_range.0, run_range.1] {
            put_coord(&mut out, v);
        }
        out.extend([0; 12]);
    }
    out.extend([0; 24]);
    if let Some((n, total_ms, left_ms, outbound)) = trip {
        out.extend([1, 0, 0, 0, 10, 0, 0, 0]);
        out.extend(n.to_le_bytes());
        put_pos(&mut out, o);
        put_pos(&mut out, o);
        out.extend([total_ms.to_le_bytes(), left_ms.to_le_bytes()].concat());
        out.extend([outbound, 0]);
    } else {
        out.extend([0; 4]);
    }
    out.extend([crew, 0, 0, 0, 0, 1, 0, 0, 0, 8, 0]);
    out.extend(b"etcher#1");
    out.extend(centre().0);
    out.push(goal);
    out.extend([0; 62]);
    out
}

#[test]
fn aisle_window_bottleneck_and_unloaded_chunk_work_together() {
    let origin = BlockPos::new(0, 0, 0);
    let (mut world, mut site) = new_site(origin, true);
    let mut io = io_with(0, false);
    step_ms(&world, &mut site, &mut io, 100_000, 50);
    let card = site.fix_card(origin, 0, centre(), Goal::Speed).unwrap();
    io.stock = 200;

    world.set(&mut site, at(origin, 1, 0, 2), CRATE);
    let mut routed = false;
    for _ in 0..40 {
        step_ms(&world, &mut site, &mut io, 50, 50);
        if site.trips(origin).iter().any(|t| !t.route.is_empty()) {
            routed = true;
            break;
        }
    }
    assert!(routed, "绕行路径应有地面途经点");

    let home = origin.chunk();
    world.1.push(home);
    site.recheck(&world);
    assert_eq!(site.card(origin, 0), Some(card));
    assert!(site.view(origin).unwrap().formed);

    world.1.clear();
    site.on_events(&world, &[WorldEvent::ChunkLoaded(home)]);
    step_ms(&world, &mut site, &mut io, WINDOW_TICKS * 50 + 5_000, 50);
    let neck = site
        .view(origin)
        .unwrap()
        .bottleneck
        .expect("应给出瓶颈诊断");
    assert_eq!((neck.model.as_str(), neck.cause), ("etcher", Cause::Full));
    assert_eq!(site.card(origin, 0), Some(card));
    assert!(io.got.get(&Res::Item(20)).copied().unwrap_or(0) > 0);
    assert_eq!(io.got.get(&Res::Item(30)).copied().unwrap_or(0), 0);
}

#[test]
fn blocked_output_reports_output_bottleneck_and_drains_when_cleared() {
    let origin = BlockPos::new(0, 0, 0);
    let mut kit = windowed_catalog();
    kit.devices[0].recipe.outputs = vec![(20, 1024)];
    kit.devices[0].window = false;
    let (mut world, mut site) = (Grid::default(), PlantSite::new(kit));
    build_at(&mut world, &mut site, origin, true);
    let mut io = io_with(50, true);
    step_ms(&world, &mut site, &mut io, 110_000 + WINDOW_TICKS * 50, 50);
    let view = site.view(origin).unwrap();
    assert_eq!(view.stall, Some(Stall::Output(Res::Item(20))));
    assert_eq!(view.bottleneck.unwrap().cause, Cause::Output(Res::Item(20)));
    assert_eq!(io.got.values().sum::<u64>(), 0);

    io.blocked = false;
    step_ms(&world, &mut site, &mut io, 10_000, 50);
    assert!(io.got.get(&Res::Item(20)).copied().unwrap_or(0) > 0);
}

#[test]
fn save_load_roundtrip_and_rejection_of_invalid_payloads() {
    let origin = BlockPos::new(0, 0, 0);
    let (world, mut site) = new_site(origin, true);
    let crew = crew_of(true, true, true);
    assert!(site.set_crew(origin, crew));
    step_ms(&world, &mut site, &mut Io::default(), 95_000, 50);
    let card = site.fix_card(origin, 0, centre(), Goal::Material).unwrap();

    let mut io = io_with(16, false);
    for _ in 0..20 {
        step_ms(&world, &mut site, &mut io, 50, 50);
        if !site.trips(origin).is_empty() {
            break;
        }
    }
    assert!(!site.trips(origin).is_empty());

    let bytes = site.save();
    let mut loaded = PlantSite::new(windowed_catalog());
    loaded.load(&bytes).unwrap();
    loaded.on_events(&world, &[WorldEvent::ChunkLoaded(origin.chunk())]);
    assert_eq!(loaded.crew(origin), Some(crew));
    assert_eq!(loaded.card(origin, 0), Some(card));
    assert_eq!(loaded.trips(origin), site.trips(origin));
    assert_eq!(loaded.view(origin).unwrap().bottleneck, None);
    assert_eq!(loaded.save(), bytes);

    let mut guard = PlantSite::new(windowed_catalog());
    guard.load(&bytes).unwrap();
    let mut trailing = bytes.clone();
    trailing.push(0);
    let bad_cases = [
        Vec::new(),
        vec![0],
        vec![4],
        vec![9],
        vec![255],
        bytes[..bytes.len() - 1].to_vec(),
        bytes[..bytes.len() / 2].to_vec(),
        trailing,
        v8_payload(2, (0, 0), None, 0, 0),
        v8_payload(1, (5, 4), None, 0, 0),
        v8_payload(0, (0, 0), Some((0, 100, 0, 0)), 0, 0),
        v8_payload(0, (0, 0), Some((1, 100, 101, 0)), 0, 0),
        v8_payload(0, (0, 0), Some((1, 100, 50, 2)), 0, 0),
        v8_payload(0, (0, 0), None, 8, 0),
        v8_payload(0, (0, 0), None, 0, 3),
    ];
    for bad in bad_cases {
        assert!(guard.load(&bad).is_err(), "len={}", bad.len());
    }
    assert_eq!(guard.save(), bytes);
}

#[test]
fn step_size_invariance_holds_across_aisle_window_and_crew() {
    let origin = BlockPos::new(0, 0, 0);
    let mut results = Vec::new();
    for dt in [50u64, 250, 1_000] {
        let (world, mut site) = new_site(origin, true);
        let crew = crew_of(true, false, true);
        site.set_crew(origin, crew);
        let mut io = io_with(64, false);
        step_ms(&world, &mut site, &mut io, 95_000, dt);
        site.fix_card(origin, 0, centre(), Goal::Speed).unwrap();
        step_ms(&world, &mut site, &mut io, WINDOW_TICKS * 50 + 5_000, dt);
        let snap = (
            site.save(),
            site.view(origin).unwrap(),
            site.trips(origin).to_vec(),
            io.got,
        );
        results.push(snap);
    }
    assert_eq!(results[0], results[1]);
    assert_eq!(results[0], results[2]);
}

#[test]
fn far_64bit_coord_halls_are_isolated_and_persist() {
    let (mut world, mut site) = new_site(FAR_POS, true);
    build_at(&mut world, &mut site, FAR_NEG, false);
    let mut io = io_with(20, false);
    step_ms(&world, &mut site, &mut io, 100_000, 50);
    assert_eq!(site.hall_at(at(FAR_POS, 1, 0, 1)), Some(FAR_POS));
    assert_eq!(site.hall_at(at(FAR_NEG, 1, 0, 1)), Some(FAR_NEG));
    assert_eq!(site.hall_at(at(FAR_POS, 5, 0, 2)), None);

    let card = site.fix_card(FAR_POS, 0, centre(), Goal::Speed).unwrap();
    let crew = crew_of(true, false, true);
    site.set_crew(FAR_POS, crew);
    world.set(&mut site, at(FAR_POS, 5, 0, 2), DOOR_OPEN);
    assert_eq!(site.view(FAR_POS).unwrap().stall, Some(Stall::DoorOpen));
    assert_eq!(site.view(FAR_NEG).unwrap().open_doors, 0);
    assert_eq!(site.card(FAR_NEG, 0), None);
    assert_eq!(site.crew(FAR_NEG), Some(Crew::default()));

    let bytes = site.save();
    let mut loaded = PlantSite::new(windowed_catalog());
    loaded.load(&bytes).unwrap();
    let events = [
        WorldEvent::ChunkLoaded(FAR_POS.chunk()),
        WorldEvent::ChunkLoaded(FAR_NEG.chunk()),
    ];
    loaded.on_events(&world, &events);
    assert_eq!(loaded.card(FAR_POS, 0), Some(card));
    assert_eq!(loaded.card(FAR_NEG, 0), None);
    assert_eq!(loaded.save(), bytes);
    assert_eq!(loaded.hall_at(at(FAR_POS, 1, 0, 1)), Some(FAR_POS));
    assert_eq!(loaded.hall_at(at(FAR_NEG, 1, 0, 1)), Some(FAR_NEG));
}
