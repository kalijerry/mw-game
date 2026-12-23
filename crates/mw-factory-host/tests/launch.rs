//! 整座发射场走工厂宿主：火箭和推进剂从货格进、任务带回来的东西从货格出；缺件、没电、命令和存档。

mod hall_kit;

use hall_kit::Hall;
use mw_factory_host::{FactoryState, Motion, RocketAct};
use mw_mod_launch::{Phase, SiteStall};
use mw_save::DirStore;
use mw_world::{coord, BlockPos, Chunk, ChunkPos, AIR, CHUNK_SIZE};

const PAD: BlockPos = BlockPos::new(60, 8, 30);
const TOWER: BlockPos = BlockPos::new(60, 8, 50);
const DOCK: BlockPos = BlockPos::new(20, 8, 30);
const DESK: BlockPos = BlockPos::new(40, 8, 60);

struct Range(Hall);

impl Range {
    fn open(store: Option<&mut DirStore>) -> Self {
        let mut hall = Hall::open(store);
        let span = 100 / coord(CHUNK_SIZE) + 2;
        for x in -1..=span {
            for (y, z) in (-1..4).flat_map(|y| (-1..=span).map(move |z| (y, z))) {
                hall.world
                    .insert_chunk(ChunkPos::new(x, y, z), Chunk::filled(AIR));
            }
        }
        Self(hall)
    }

    fn built() -> Self {
        let mut r = Self::open(None);
        let site = [
            (PAD, "launch_pad_t6"),
            (TOWER, "launch_tower_t6"),
            (DOCK, "crawler_dock_t6"),
            (DESK, "launch_desk_t6"),
        ];
        for (at, block) in site {
            r.0.put(at, block);
        }
        // 控制台五格宽，线缆贴在它右边；加注和倒计时用电多，一台电源带不动。
        let cable = DESK.offset([3, 0, 0]);
        r.0.put(cable, "cable_t6");
        for side in [[1, 0, 0], [0, 1, 0], [0, 0, 1], [0, 0, -1]] {
            r.0.put(cable.offset(side), "creative_source");
        }
        r.0.run(100);
        r
    }

    fn give(&mut self, at: BlockPos, key: &str, n: u32) {
        let item = self.0.item(key);
        let put = |m: &mut mw_machine::Machine| m.input.insert(item, n);
        assert_eq!(self.0.state.industry.with_machine(at, put), Some(n));
    }

    fn stall(&self) -> Option<SiteStall> {
        self.0.state.launch_view(PAD).unwrap().stall
    }

    fn phase(&self) -> Phase {
        self.0.state.launch_view(PAD).unwrap().state.phase
    }

    fn acts(&self) -> Vec<RocketAct> {
        let marks = self.0.state.rocket_marks([PAD.x, PAD.y, PAD.z], 64);
        marks.iter().map(|m| m.act).collect()
    }
}

#[test]
fn a_rocket_put_in_the_dock_flies_and_brings_its_cargo_back() {
    let mut r = Range::built();
    assert_eq!(r.stall(), Some(SiteStall::NoRocket));
    r.give(DOCK, "rocket_sounding", 1);
    r.0.run(1_000);
    assert!(matches!(r.phase(), Phase::Roll { kind: 0, .. }));
    assert_eq!(r.acts(), [RocketAct::Haul]);
    // 坞到台 40 格，半秒一格，走 20 秒；到了没有推进剂就等着。
    r.0.run(22_000);
    assert_eq!(r.stall(), Some(SiteStall::NoFuel));
    r.give(PAD, "propellant_can", 10);
    r.0.run(1_000);
    assert!(matches!(r.phase(), Phase::Fuel { .. }));
    assert_eq!(r.0.state.motion(PAD), Motion::Run);
    // 六罐 2.4 秒加完，倒数 10 秒，升空 40 秒。
    r.0.run(5_000);
    assert!(matches!(r.phase(), Phase::Count { .. }));
    assert!(r.acts().contains(&RocketAct::Count));
    r.0.run(12_000);
    assert!(r.acts().contains(&RocketAct::Climb));
    assert_eq!(r.0.output(DOCK, "stellar_particle"), 0);
    // 任务两分钟，返回舱落地才有货，而且只结一次。
    r.0.run(125_000);
    assert_eq!(r.0.output(DOCK, "stellar_particle"), 8);
    assert_eq!(r.0.state.launch_view(PAD).unwrap().state.tank, 4);
    r.0.run(60_000);
    assert_eq!(r.0.output(DOCK, "stellar_particle"), 8);
}

#[test]
fn a_reusable_booster_lands_back_long_before_the_capsule() {
    let mut r = Range::built();
    r.give(DOCK, "rocket_reusable", 1);
    r.give(PAD, "propellant_can", 40);
    // 路上 20 秒、加注 16 秒、倒数 10 秒、升空 40 秒、落回 25 秒，合计不到两分钟。
    r.0.run(120_000);
    assert_eq!(r.0.output(DOCK, "rocket_booster_used"), 1);
    assert_eq!(r.0.output(DOCK, "stellar_particle"), 0);
}

#[test]
fn each_missing_part_is_named() {
    for (at, want) in [
        (TOWER, SiteStall::NoTower),
        (DOCK, SiteStall::NoDock),
        (DESK, SiteStall::NoDesk),
        (DESK.offset([3, 0, 0]), SiteStall::Power),
    ] {
        let mut r = Range::built();
        r.0.world.set_block(at, AIR);
        r.0.sweep();
        r.0.run(200);
        assert_eq!(r.stall(), Some(want));
    }
}

#[test]
fn a_held_pad_waits_for_the_button() {
    let mut r = Range::built();
    assert!(r.0.state.order_launch(DESK, "launch:hold"));
    assert!(!r.0.state.order_launch(DESK, "launch:go"));
    assert!(!r.0.state.order_launch(DESK, "launch:now"));
    r.give(DOCK, "rocket_sounding", 1);
    r.give(PAD, "propellant_can", 6);
    r.0.run(60_000);
    assert_eq!(r.stall(), Some(SiteStall::Held));
    assert!(r.0.state.order_launch(DESK, "launch:go"));
    r.0.run(1_000);
    assert!(matches!(r.phase(), Phase::Count { .. }));
}

#[test]
fn a_saved_range_carries_on_with_the_mission_in_flight() {
    let dir = std::env::temp_dir().join(format!("mw-launch-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut r = Range::built();
    r.give(DOCK, "rocket_sounding", 1);
    r.give(PAD, "propellant_can", 6);
    r.0.run(80_000);
    let up = r.0.state.launch_view(PAD).unwrap();
    assert_eq!(up.state.flights.len(), 1);
    let mut store = DirStore::create(&dir, &r.0.reg, Default::default()).unwrap();
    assert!(r.0.state.save_domains(&mut store).is_empty());

    let now = r.0.state.industry.now_ms();
    let mut again = Range::open(Some(&mut store));
    again.0.state.align(now, &mut store).unwrap();
    assert_eq!(again.0.state.launch_view(PAD), Some(up));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn every_rocket_has_a_name_for_the_page() {
    let known: Vec<_> = (0..4).map(FactoryState::rocket_key).collect();
    assert!(known[..3].iter().all(Option::is_some) && known[3].is_none());
}
