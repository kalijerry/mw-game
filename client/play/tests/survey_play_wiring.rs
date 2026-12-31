//! 勘测图层、探矿钻采样、制图坐标与来源表在 `mw-play` 层的接线集成测试：
//! 覆盖 0→1→2→3 跃迁、非法输入与坏包拒收、CRDT 增量同步与步长无关确定性、
//! 远坐标 64 位 `Coord` 精度及钻探/来源查询接线。

use mw_packs::survey::{SiteKey, SiteKind, VeinMeta};
use mw_play::cartography::{ClientCartography, SPYGLASS_FOV_SCALE};
use mw_play::SurveyClientState;
use mw_world::{coord, Coord};

const FAR_X: Coord = coord(1_000_000_003);
const FAR_Y: Coord = coord(48);
const FAR_Z: Coord = coord(-1_000_000_005);
const HIGH_SHIFT: Coord = 4_294_967_296;

fn key(kind: SiteKind, dx: Coord, y: Coord, dz: Coord) -> SiteKey {
    let pos = [FAR_X + dx, y, FAR_Z + dz];
    SiteKey { kind, pos }
}

fn vein(arch: u8, dir: u8, band: (i64, i64), grade: [u8; 4]) -> VeinMeta {
    VeinMeta {
        archetype: Some(arch),
        strike_dir: Some(dir),
        depth_band: Some(band),
        grade_shell_summary: Some(grade),
    }
}

#[test]
fn survey_client_stages_and_depth_slices_at_far_coords() {
    let pos = [FAR_X, FAR_Y, FAR_Z];
    let shifted = [FAR_X + HIGH_SHIFT, FAR_Y, FAR_Z];
    let (k, sk) = (
        key(SiteKind::Deposit, 0, FAR_Y, 0),
        SiteKey {
            kind: SiteKind::Deposit,
            pos: shifted,
        },
    );
    let mut s = SurveyClientState::new();
    assert!(s.get(k).is_none() && s.grade_slice_at_depth(pos, FAR_Y).is_none());

    s.discover_deposit(pos);
    let e1 = s.get(k).unwrap();
    assert_eq!((e1.level, e1.reading, e1.vein_meta), (1, None, None));

    s.record_hammer_sample(pos, Some(2), Some(3), Some((16, 64)))
        .unwrap();
    let e1p = s.get(k).unwrap();
    assert_eq!((e1p.level, e1p.reading), (1, None));
    assert_eq!(e1p.vein_meta.unwrap().depth_band, Some((16, 64)));
    assert!(s.grade_slice_at_depth(pos, 32).is_none());

    let meta = vein(2, 3, (16, 64), [15, 25, 40, 20]);
    s.record_core_log(pos, meta).unwrap();
    assert_eq!(s.get(k).unwrap().level, 2);
    for y in [16, 64] {
        assert_eq!(s.grade_slice_at_depth(pos, y), Some([15, 25, 40, 20]));
    }
    for y in [15, 65] {
        assert_eq!(s.grade_slice_at_depth(pos, y), None);
    }

    s.record_radar_reading(SiteKind::Deposit, pos, 950, 12_000, Some(meta))
        .unwrap();
    let r = s.get(k).unwrap().reading.unwrap();
    assert_eq!(
        (s.get(k).unwrap().level, r.remaining, r.at_ms),
        (3, 950, 12_000)
    );

    // 仅高位 32 位不同的远坐标必须互不冲突。
    assert!(s.get(sk).is_none());
    s.discover_deposit(shifted);
    assert_eq!((s.get(sk).unwrap().level, s.get(k).unwrap().level), (1, 3));
}

#[test]
fn survey_client_rejects_invalid_inputs_and_corrupt_deltas() {
    let (pos, fluid) = ([FAR_X + 7, FAR_Y, FAR_Z - 9], [FAR_X + 11, 20, FAR_Z - 13]);
    let mut s = SurveyClientState::new();
    assert!(s.record_hammer_sample(pos, Some(7), None, None).is_err());
    assert!(s.record_hammer_sample(pos, None, Some(8), None).is_err());
    assert!(s
        .record_hammer_sample(pos, None, None, Some((50, 10)))
        .is_err());
    let bad = VeinMeta {
        grade_shell_summary: Some([10, 20, 30, 30]),
        ..Default::default()
    };
    assert!(s.record_core_log(pos, bad).is_err());
    assert!(s
        .record_radar_reading(SiteKind::FluidField, fluid, 1001, 1000, None)
        .is_err());
    assert!(s.get(key(SiteKind::Deposit, 7, FAR_Y, -9)).is_none());

    s.record_radar_reading(SiteKind::FluidField, fluid, 1000, 1000, None)
        .unwrap();
    let baseline = s.layer_hash();
    let delta = s.export_delta(2000);
    assert!(s.apply_delta(&[]).is_err());
    assert!(s.apply_delta(&delta[..delta.len() - 1]).is_err());
    let mut tampered = delta;
    tampered[0] ^= 0xff;
    assert!(s.apply_delta(&tampered).is_err());
    assert_eq!(s.layer_hash(), baseline);
}

#[test]
fn survey_client_delta_sync_is_order_independent_and_idempotent() {
    let deposit = key(SiteKind::Deposit, 1, 30, 2);
    let fluid = key(SiteKind::FluidField, 5, 12, -3);
    let ruin = key(SiteKind::Ruin, -4, 64, 8);
    let meta = vein(4, 6, (12, 44), [10, 20, 30, 40]);

    let (mut a, mut b) = (SurveyClientState::new(), SurveyClientState::new());
    a.record_core_log(deposit.pos, meta).unwrap();
    a.record_radar_reading(deposit.kind, deposit.pos, 500, 5000, Some(meta))
        .unwrap();
    a.record_radar_reading(fluid.kind, fluid.pos, 600, 6000, None)
        .unwrap();
    b.record_radar_reading(deposit.kind, deposit.pos, 480, 5000, None)
        .unwrap();
    b.record_radar_reading(ruin.kind, ruin.pos, 1, 7000, None)
        .unwrap();

    let (da, db) = (a.export_delta(8000), b.export_delta(8000));
    let (hab, hba) = (a.apply_delta(&db).unwrap(), b.apply_delta(&da).unwrap());
    assert_eq!((hab, a.layer_hash()), (hba, b.layer_hash()));
    assert_eq!(a.get(deposit).unwrap().reading.unwrap().remaining, 480);
    for k in [deposit, fluid, ruin] {
        assert_eq!(a.get(k), b.get(k));
    }
    assert_eq!(a.apply_delta(&db).unwrap(), hab);
}

#[test]
fn cartography_tracks_far_coords_and_clamps_spyglass_step() {
    let mut cart = ClientCartography::default();
    let death = [FAR_X + HIGH_SHIFT, 72, FAR_Z - HIGH_SHIFT];
    let table = [FAR_X, 65, FAR_Z];
    assert!(cart.last_death().is_none() && cart.table_pos().is_none());
    cart.set_last_death("base:overworld", death);
    cart.set_table_pos(Some(table));
    assert_eq!(cart.last_death(), Some(("base:overworld", death)));
    assert_eq!(cart.table_pos(), Some(table));
    assert_eq!(cart.step_spyglass(-1.0, false), 1.0);
    let mid = cart.step_spyglass(0.08, true);
    assert!(mid < 1.0 && mid > SPYGLASS_FOV_SCALE);
    for _ in 0..30 {
        cart.step_spyglass(0.1, true);
    }
    assert!((cart.fov_scale() - SPYGLASS_FOV_SCALE).abs() < 0.01);
    cart.set_table_pos(None);
    assert!(cart.table_pos().is_none());
}

#[cfg(feature = "factory")]
mod factory_wiring {
    use super::*;
    use mw_factory_host::ProbeCard;
    use mw_items::source::Way;
    use mw_play::{default_blocks, Conduits, Containers, Industry};
    use mw_world::{BlockAccess, BlockPos, BlockRegistry, Chunk, Registry, World, AIR};

    struct FarRig {
        reg: Registry,
        world: World,
        ind: Industry,
        cond: Conduits,
        cont: Containers,
    }

    impl FarRig {
        fn new(origin: BlockPos) -> Self {
            let reg = default_blocks().unwrap();
            let (ind, cond, cont) = (
                Industry::new(&reg).unwrap(),
                Conduits::new(&reg),
                Containers::new(&reg, 64),
            );
            let mut world = World::new();
            for dy in -3..=1 {
                world.insert_chunk(origin.chunk().offset([0, dy, 0]), Chunk::filled(AIR));
            }
            world.drain_events();
            Self {
                reg,
                world,
                ind,
                cond,
                cont,
            }
        }

        fn put(&mut self, pos: BlockPos, name: &str) {
            self.world.set_block(pos, self.reg.lookup(name).unwrap());
        }

        fn settle(&mut self) {
            let ev = self.world.drain_events();
            self.cond.on_events(&self.world, &ev);
            self.cont.on_events(&self.world, &ev);
            self.ind
                .apply_with_pipes(&self.world, &mut self.cond, &mut self.cont, &ev);
        }

        fn setup_probe(&mut self, drill: BlockPos, drive: BlockPos) {
            self.put(drill, "base:mine_probe");
            self.put(drive, "base:waterwheel_t1");
            for d in [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, 0, 1], [0, 0, -1]] {
                let side = drive.offset(d);
                if self.world.block(side) == Some(AIR) {
                    self.put(side, "base:water");
                }
            }
            self.put(drill.offset([0, -40, 0]), "base:ore_iron");
            self.put(drill.offset([0, -42, 0]), "base:ore_root_2");
            self.settle();
        }
    }

    #[test]
    fn probe_drill_sampling_is_step_independent_and_rejects_bad_targets() {
        let drill = BlockPos::new(FAR_X, 20, FAR_Z);
        let drive = BlockPos::new(FAR_X, 20, FAR_Z - 1);
        let stone = BlockPos::new(FAR_X + 2, 20, FAR_Z);
        let unloaded = BlockPos::new(FAR_X + 128, 20, FAR_Z + 128);

        let mut fine = FarRig::new(drill);
        fine.put(stone, "base:stone");
        fine.put(drill, "base:mine_probe");
        fine.settle();
        assert_eq!(fine.ind.conveyor.probe(&fine.world, stone), None);
        assert_eq!(fine.ind.conveyor.probe(&fine.world, unloaded), None);
        assert_eq!(fine.ind.conveyor.probe(&fine.world, drill), Some(None));

        fine.setup_probe(drill, drive);
        let mut coarse = FarRig::new(drill);
        coarse.setup_probe(drill, drive);
        for _ in 0..20 {
            fine.ind.tick(0.1);
        }
        for _ in 0..4 {
            coarse.ind.tick(0.5);
        }
        assert!(fine.ind.now_ms().abs_diff(coarse.ind.now_ms()) <= 1);
        let ff = fine
            .ind
            .conveyor
            .probe(&fine.world, drill)
            .flatten()
            .unwrap();
        let fc = coarse
            .ind
            .conveyor
            .probe(&coarse.world, drill)
            .flatten()
            .unwrap();
        assert_eq!(ff, fc);
        assert!(ff.ores.contains(&("iron_ore", 1)), "{ff:?}");
        assert_eq!((ff.root, ff.root_ore), (Some(42), Some("iron_ore")));

        let card = ProbeCard {
            driven: true,
            layers: ff.layers,
            root: ff.root.unwrap_or(0),
            root_ore: ff.root_ore.unwrap_or("").into(),
            root_gold: ff.root_gold,
            ores: ff.ores.into_iter().map(|(k, n)| (k.into(), n)).collect(),
        };
        let bytes = card.encode();
        assert_eq!(ProbeCard::decode(&bytes), Ok(card));
        assert!(ProbeCard::decode(&[]).is_err());
        assert!(ProbeCard::decode(&bytes[..bytes.len() - 1]).is_err());
    }

    #[test]
    fn survey_sources_and_address_book_are_wired() {
        let (items, recipes) = mw_play::default_items().unwrap();
        let book = mw_play::source_book(&items, &recipes);
        assert!(!recipes
            .makers(items.id("gate_address_book").unwrap())
            .is_empty());
        for tier in 1..=7 {
            let (s, d) = (
                format!("region_sample_t{tier}"),
                format!("core_drill_t{tier}"),
            );
            assert!(book
                .of(&s)
                .iter()
                .any(|x| x.way == Way::Interact && x.needs.contains(&d)));
        }
        assert!(book.of("nonexistent_survey_item").is_empty());
    }
}
