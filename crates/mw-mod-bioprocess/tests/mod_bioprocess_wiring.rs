//! `mw-mod-bioprocess` 集成测试：清单、状态族识别、事件维护、机房算力汇总、存档回读与边界校验。

use std::collections::{BTreeMap, BTreeSet};

use mw_mod_bioprocess::{Halls, NeuralSite, Source, Tally, MANIFEST};
use mw_runtime::SemVer;
use mw_world::{
    BlockDef, BlockId, BlockPos, BlockRegistry, ChunkPos, Coord, StateInfo, StateKind, WorldEvent,
    AIR,
};

const SWITCH_NAME: &str = "agg_switch";
const RACK_NAME: &str = "neural_rack";
const OTHER_ID: BlockId = BlockId(1);
const SWITCH_FIRST: BlockId = BlockId(2);
const RACK_ID: BlockId = BlockId(6);

struct TestBlocks {
    defs: BTreeMap<BlockId, BlockDef>,
    by_name: BTreeMap<String, BlockId>,
}

impl TestBlocks {
    fn new() -> Self {
        let mut defs = BTreeMap::new();
        let mut by_name = BTreeMap::new();
        defs.insert(OTHER_ID, BlockDef::solid("base:filler", 0));
        by_name.insert("base:filler".into(), OTHER_ID);
        for index in 0..StateKind::Facing4.variants() {
            let id = BlockId(SWITCH_FIRST.0 + u32::from(index));
            let mut def = BlockDef::solid("base:agg_switch", 1);
            def.state = Some(StateInfo {
                first: SWITCH_FIRST,
                kind: StateKind::Facing4,
                index,
            });
            defs.insert(id, def);
        }
        by_name.insert(format!("base:{SWITCH_NAME}"), SWITCH_FIRST);
        defs.insert(RACK_ID, BlockDef::solid("base:neural_rack", 2));
        by_name.insert(format!("base:{RACK_NAME}"), RACK_ID);
        Self { defs, by_name }
    }
}

impl BlockRegistry for TestBlocks {
    fn def(&self, id: BlockId) -> Option<&BlockDef> {
        self.defs.get(&id)
    }
    fn lookup(&self, name: &str) -> Option<BlockId> {
        self.by_name.get(name).copied()
    }
    fn len(&self) -> usize {
        self.defs.len() + 1
    }
}

#[derive(Default)]
struct TestHalls {
    assignments: BTreeMap<BlockPos, BlockPos>,
    stopped: BTreeSet<BlockPos>,
    starved: BTreeSet<BlockPos>,
}

impl TestHalls {
    fn assign(&mut self, hall: BlockPos, positions: &[BlockPos]) {
        for &pos in positions {
            self.assignments.insert(pos, hall);
        }
    }
}

impl Halls for TestHalls {
    fn hall_of(&self, pos: BlockPos) -> Option<BlockPos> {
        self.assignments.get(&pos).copied()
    }
    fn running(&self, rack: BlockPos) -> bool {
        !self.stopped.contains(&rack)
    }
    fn starved(&self, terminal: BlockPos) -> bool {
        self.starved.contains(&terminal)
    }
}

fn p(x: Coord, y: Coord, z: Coord) -> BlockPos {
    BlockPos::new(x, y, z)
}

fn changed(pos: BlockPos, old: BlockId, new: BlockId) -> WorldEvent {
    WorldEvent::BlockChanged { pos, old, new }
}

fn new_site() -> NeuralSite {
    NeuralSite::new(&TestBlocks::new(), SWITCH_NAME, RACK_NAME)
}

#[test]
fn manifest_metadata_matches_bioprocess_pack() {
    assert_eq!(MANIFEST.id, "bioprocess");
    assert_eq!(MANIFEST.version, SemVer::new(0, 2, 0));
    assert_eq!(MANIFEST.engine_min, SemVer::new(0, 2, 0));
    assert!(MANIFEST.deps.is_empty());
    assert!(MANIFEST.conflicts.is_empty());
    assert_eq!(MANIFEST.namespaces, &["bioprocess"]);
    assert_eq!(MANIFEST.domains, &["workshop_bioprocess"]);
}

#[test]
fn registry_variants_and_world_events_drive_site_membership() {
    let mut site = new_site();
    let (hall, sw_pos, rack_pos) = (p(0, 0, 0), p(0, 1, 0), p(0, 1, 1));
    let mut halls = TestHalls::default();
    halls.assign(hall, &[sw_pos, rack_pos]);

    // 未知方块和区块生命周期事件不会产生记录。
    site.apply(&[
        WorldEvent::ChunkLoaded(ChunkPos::new(0, 0, 0)),
        changed(sw_pos, AIR, OTHER_ID),
        WorldEvent::ChunkUnloaded(ChunkPos::new(0, 0, 0)),
    ]);
    assert!(site.tallies(&halls).is_empty() && site.sources(&halls).is_empty());

    // 任意朝向变体的交换机柜和机架均会被识别。
    for index in 0..StateKind::Facing4.variants() {
        let variant = BlockId(SWITCH_FIRST.0 + u32::from(index));
        site.apply(&[changed(sw_pos, AIR, variant)]);
        site.apply(&[changed(rack_pos, AIR, RACK_ID)]);
        let sources = site.sources(&halls);
        assert_eq!(sources.len(), 1);
        assert_eq!((sources[0].at, sources[0].group), (sw_pos, hall));
        assert_eq!(sources[0].tally.working, 1);
    }

    // 同一格从交换机柜替换为机架后不再重复充当交换机柜来源。
    site.apply(&[changed(sw_pos, SWITCH_FIRST, RACK_ID)]);
    assert!(site.sources(&halls).is_empty());
    assert_eq!(site.tallies(&halls)[&hall].racks, 2);

    // 拆除机架后机房从结果中移除。
    site.apply(&[changed(sw_pos, RACK_ID, AIR)]);
    site.apply(&[changed(rack_pos, RACK_ID, AIR)]);
    assert!(site.tallies(&halls).is_empty());

    // 方块表缺少对应名称时不识别任何方块。
    let mut missing = NeuralSite::new(&TestBlocks::new(), "missing_switch", "missing_rack");
    missing.apply(&[changed(sw_pos, AIR, SWITCH_FIRST)]);
    missing.apply(&[changed(rack_pos, AIR, RACK_ID)]);
    assert!(missing.tallies(&halls).is_empty() && missing.sources(&halls).is_empty());
}

#[test]
fn tallies_and_sources_follow_hall_loop_and_starvation_rules() {
    let mut site = new_site();
    let (hall_a, hall_b) = (p(0, 0, 0), p(100, 0, 0));
    let (sw_a1, sw_a2, sw_b) = (p(0, 1, 0), p(1, 1, 0), p(100, 1, 0));
    let orphan_rack = p(500, 1, 0);
    let racks_a = [p(0, 1, 1), p(1, 1, 1), p(2, 1, 1), p(3, 1, 1)];

    let mut halls = TestHalls::default();
    halls.assign(hall_a, &[sw_a1, sw_a2]);
    halls.assign(hall_a, &racks_a);
    halls.assign(hall_b, &[sw_b]);

    let mut events = vec![
        changed(sw_a1, AIR, SWITCH_FIRST),
        changed(sw_a2, AIR, BlockId(SWITCH_FIRST.0 + 1)),
        changed(sw_b, AIR, SWITCH_FIRST),
        changed(orphan_rack, AIR, RACK_ID),
    ];
    events.extend(racks_a.into_iter().map(|r| changed(r, AIR, RACK_ID)));
    site.apply(&events);

    // 四台紧挨形成大回路（每台 1+1 算力，2 路调度），两台交换机柜共用同一组键。
    let tally = Tally {
        racks: 4,
        working: 4,
        loops: 1,
        halted: 0,
        unlinked: 0,
        units: 8,
        slots: 8,
    };
    let expected = vec![
        Source {
            at: sw_a1,
            group: hall_a,
            tally,
        },
        Source {
            at: sw_a2,
            group: hall_a,
            tally,
        },
    ];
    assert_eq!(site.sources(&halls), expected);

    // 供电不足：算力和调度减半，机架与回路计数不变。
    halls.starved.insert(hall_a);
    let starved = site.tallies(&halls)[&hall_a];
    assert_eq!(
        (starved.units, starved.slots, starved.working, starved.loops),
        (4, 4, 4, 1)
    );

    // 回路中任一台停止运行：整条回路停止产出。
    halls.starved.clear();
    halls.stopped.insert(racks_a[2]);
    let halted = site.tallies(&halls)[&hall_a];
    assert_eq!(
        (halted.halted, halted.working, halted.units, halted.slots),
        (1, 0, 0, 0)
    );
}

#[test]
fn save_and_load_roundtrip_and_large_64bit_coords() {
    let (bx, bz): (Coord, Coord) = (1_000_000_000_000, -1_000_000_000_000);
    let (hall, sw) = (p(bx, 0, bz), p(bx, 1, bz));
    let (rack1, rack2) = (p(bx, 1, bz + 1), p(bx + 1, 1, bz + 1));
    let mut halls = TestHalls::default();
    halls.assign(hall, &[sw, rack1, rack2]);

    // 两种插入顺序保存得到的字节必须完全一致。
    let mut site_a = new_site();
    site_a.apply(&[
        changed(sw, AIR, SWITCH_FIRST),
        changed(rack1, AIR, RACK_ID),
        changed(rack2, AIR, RACK_ID),
    ]);
    let mut site_b = new_site();
    site_b.apply(&[
        changed(rack2, AIR, RACK_ID),
        changed(rack1, AIR, RACK_ID),
        changed(sw, AIR, SWITCH_FIRST),
    ]);
    let bytes = site_a.save();
    assert_eq!(bytes, site_b.save());

    let mut restored = new_site();
    assert!(restored.load(&bytes).is_ok());
    assert_eq!(restored.tallies(&halls), site_a.tallies(&halls));
    assert_eq!(restored.sources(&halls), site_a.sources(&halls));

    // 空站点同样支持往返存档读档。
    let empty_bytes = new_site().save();
    assert!(restored.load(&empty_bytes).is_ok());
    assert!(restored.tallies(&halls).is_empty() && restored.sources(&halls).is_empty());
}

#[test]
fn load_rejects_corrupted_payloads_without_mutating_state() {
    let mut site = new_site();
    let (hall, sw, rack) = (p(0, 0, 0), p(0, 1, 0), p(0, 1, 1));
    site.apply(&[changed(sw, AIR, SWITCH_FIRST), changed(rack, AIR, RACK_ID)]);
    let mut halls = TestHalls::default();
    halls.assign(hall, &[sw, rack]);
    let before = site.sources(&halls);
    let valid = site.save();

    let mut wrong_version = valid.clone();
    wrong_version[0] = 2;
    let mut trailing_byte = valid.clone();
    trailing_byte.push(0);
    let truncated_pos = valid[..valid.len() - 1].to_vec();

    // 构造第一组包含两个相同坐标的损坏载荷。
    let mut dup = vec![valid[0]];
    dup.extend(2u32.to_le_bytes());
    let first_end = 1 + 4 + (valid.len() - 1 - 8) / 2;
    let entry = &valid[5..first_end];
    dup.extend_from_slice(entry);
    dup.extend_from_slice(entry);
    dup.extend(0u32.to_le_bytes());

    let bad_payloads = [
        Vec::new(),
        vec![0],
        vec![1, 0, 0],
        wrong_version,
        truncated_pos,
        trailing_byte,
        dup,
    ];
    for bad in bad_payloads {
        assert!(site.load(&bad).is_err());
        assert_eq!(site.sources(&halls), before);
    }
}
