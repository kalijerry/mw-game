//! 反物质模组层接线、编解码容错、步长无关确定性与 64 位远坐标隔离测试。

use mw_antimatter::{TrapSize, BOTTLE_LIMIT_MILLIS};
use mw_mod_antimatter::{AntimatterSite, Cell, Utilities, MANIFEST};
use mw_world::{BlockDef, BlockPos, BlockRegistry, Coord, Registry, WorldEvent, AIR};

const NAMES: [(&str, Cell); 5] = [
    ("target", Cell::Target),
    ("trap_small", Cell::Trap(TrapSize::Small)),
    ("trap_large", Cell::Trap(TrapSize::Large)),
    ("power", Cell::Power),
    ("dock", Cell::Dock),
];
const FAR_BASE: Coord = 50_000_000_000;

struct FixedLab {
    beam: Option<u32>,
    cold: bool,
}

impl Utilities for FixedLab {
    fn beam(&self, _: BlockPos) -> Option<u32> {
        self.beam
    }
    fn cold(&self, _: BlockPos) -> bool {
        self.cold
    }
}

const ONLINE: FixedLab = FixedLab {
    beam: Some(1_000),
    cold: true,
};
const NO_COLD: FixedLab = FixedLab {
    beam: None,
    cold: false,
};
const COLD_IDLE: FixedLab = FixedLab {
    beam: None,
    cold: true,
};

struct OnlyAt(BlockPos);

impl Utilities for OnlyAt {
    fn beam(&self, target: BlockPos) -> Option<u32> {
        (target == self.0).then_some(1_000)
    }
    fn cold(&self, _: BlockPos) -> bool {
        true
    }
}

fn registry() -> Registry {
    let mut reg = Registry::new();
    for (name, _) in NAMES {
        let def = BlockDef::solid(&format!("base:{name}"), 0);
        reg.register(def).unwrap();
    }
    reg
}

fn p(x: Coord, y: Coord, z: Coord) -> BlockPos {
    BlockPos::new(x, y, z)
}

fn set(site: &mut AntimatterSite, reg: &Registry, pos: BlockPos, name: Option<&str>) {
    let new = name.map_or(AIR, |n| reg.lookup(&format!("base:{n}")).unwrap());
    let ev = WorldEvent::BlockChanged { pos, old: AIR, new };
    site.apply(&[ev]);
}

fn shipping(reg: &Registry) -> AntimatterSite {
    let mut s = AntimatterSite::new(reg, &NAMES);
    set(&mut s, reg, p(0, 0, 0), Some("target"));
    set(&mut s, reg, p(2, 0, 0), Some("trap_small"));
    set(&mut s, reg, p(3, 0, 0), Some("dock"));
    set(&mut s, reg, p(4, 0, 0), Some("power"));
    set(&mut s, reg, p(30, 0, 0), Some("dock"));
    set(&mut s, reg, p(31, 0, 0), Some("trap_small"));
    set(&mut s, reg, p(32, 0, 0), Some("power"));
    s
}

#[test]
fn manifest_and_block_registration_wiring() {
    assert_eq!(MANIFEST.id, "antimatter");
    assert_eq!(MANIFEST.namespaces, &["antimatter"]);
    assert!(MANIFEST.deps.is_empty() && MANIFEST.conflicts.is_empty());

    let reg = registry();
    let names = [
        ("target", Cell::Target),
        ("nonexistent_block", Cell::Power),
        ("trap_large", Cell::Trap(TrapSize::Large)),
    ];
    let mut s = AntimatterSite::new(&reg, &names);
    let (target, large, unknown) = (p(0, 0, 0), p(2, 0, 0), p(4, 0, 0));
    set(&mut s, &reg, target, Some("target"));
    set(&mut s, &reg, large, Some("trap_large"));
    set(&mut s, &reg, unknown, Some("power"));

    assert!(s.is_target(target) && !s.is_target(large));
    assert_eq!(s.trap(large).unwrap().capacity, TrapSize::Large.capacity());
    assert_eq!(s.trap(target), None);
    assert_eq!(s.dock(unknown), None);
}

#[test]
fn dual_power_and_cold_loss_reserve_wiring() {
    let reg = registry();
    let mut s = AntimatterSite::new(&reg, &NAMES);
    let (target, trap, pa, pb) = (p(0, 0, 0), p(2, 0, 0), p(3, 0, 0), p(2, 0, 2));
    set(&mut s, &reg, target, Some("target"));
    set(&mut s, &reg, trap, Some("trap_small"));
    set(&mut s, &reg, pa, Some("power"));
    set(&mut s, &reg, pb, Some("power"));

    s.advance(1_200_000, &ONLINE);
    let t = s.trap(trap).unwrap();
    assert_eq!((t.stored, t.reserve_millis), (2, 60_000));

    // 拆掉第一路配电柜，第二路继续维持供电。
    set(&mut s, &reg, pa, None);
    s.advance(60_000, &ONLINE);
    let t = s.trap(trap).unwrap();
    assert_eq!((t.stored, t.reserve_millis), (2, 60_000));

    // 失冷消耗后备电；恢复深冷后回充且不排空，耗尽后安全排空。
    s.advance(40_000, &NO_COLD);
    let t = s.trap(trap).unwrap();
    assert_eq!((t.stored, t.reserve_millis), (2, 20_000));
    s.advance(15_000, &COLD_IDLE);
    assert_eq!(s.trap(trap).unwrap().reserve_millis, 35_000);
    s.advance(35_000, &NO_COLD);
    let t = s.trap(trap).unwrap();
    assert_eq!((t.stored, t.reserve_millis, s.dumped()), (0, 0, 2));
}

#[test]
fn nearest_trap_fill_overflow_and_atomic_take_near() {
    let reg = registry();
    let mut s = AntimatterSite::new(&reg, &NAMES);
    let (target, near, far, power) = (p(0, 0, 0), p(1, 0, 0), p(3, 0, 0), p(2, 0, 0));
    set(&mut s, &reg, target, Some("target"));
    set(&mut s, &reg, near, Some("trap_small"));
    set(&mut s, &reg, far, Some("trap_small"));
    set(&mut s, &reg, power, Some("power"));

    // 17 份：近阱先装满 16 份，溢出 1 份落入远阱。
    s.advance(17 * 600_000, &ONLINE);
    assert_eq!(s.trap(near).unwrap().stored, 16);
    assert_eq!(s.trap(far).unwrap().stored, 1);
    assert_eq!(s.dumped(), 0);

    let consumer = p(2, 0, 1);
    assert!(!s.has_near(consumer, 18) && !s.take_near(consumer, 18));
    assert_eq!(s.trap(near).unwrap().stored, 16);
    assert_eq!(s.trap(far).unwrap().stored, 1);
    assert!(s.has_near(consumer, 17) && s.take_near(consumer, 17));
    assert_eq!(s.trap(near).unwrap().stored, 0);
    assert_eq!(s.trap(far).unwrap().stored, 0);
}

#[test]
fn dock_teardown_and_timeout_drain() {
    let reg = registry();
    let mut s = shipping(&reg);
    let (src, dst) = (p(3, 0, 0), p(30, 0, 0));

    s.advance(2_400_000, &ONLINE);
    assert_eq!(s.dock(src).unwrap().units, 4);

    // 拆掉收瓶台后等待超时排空。
    set(&mut s, &reg, dst, None);
    let dumped_before = s.dumped();
    s.advance(BOTTLE_LIMIT_MILLIS, &COLD_IDLE);
    assert_eq!(s.dock(src).unwrap().units, 0);
    assert_eq!(s.dumped(), dumped_before + 4);

    // 重建收瓶台并再次发瓶，在途拆掉发瓶台应直接丢弃该瓶。
    set(&mut s, &reg, dst, Some("dock"));
    s.advance(2_400_000, &ONLINE);
    assert_eq!(s.dock(src).unwrap().units, 4);
    set(&mut s, &reg, src, None);
    assert_eq!(s.dock(src), None);
}

#[test]
fn save_load_roundtrip_and_rejects_bad_payloads() {
    let reg = registry();
    let mut s = shipping(&reg);
    set(&mut s, &reg, p(2, 0, 2), Some("trap_large"));

    // 推进至发瓶在途并保留 450ms 亚秒余数。
    s.advance(2_400_450, &ONLINE);
    let saved = s.save();
    let mut restored = AntimatterSite::new(&reg, &NAMES);
    restored.load(&saved).unwrap();
    assert_eq!(restored.save(), saved);

    let mut bad: Vec<Vec<u8>> = vec![vec![]];
    for ver in [0_u8, 1, 3, u8::MAX] {
        let mut buf = saved.clone();
        buf[0] = ver;
        bad.push(buf);
    }
    for cut in [1, saved.len() / 2, saved.len() - 1] {
        bad.push(saved[..cut].to_vec());
    }
    let mut trailing = saved.clone();
    trailing.push(0xAA);
    bad.push(trailing);

    // 首条 cell 记录（坐标 (0, 0, 0)）的 kind 字节紧跟版本、余数、排空、计数与编码坐标之后。
    let mut first_pos = Vec::new();
    mw_world::put_pos(&mut first_pos, p(0, 0, 0));
    let kind_offset = 1 + 8 + 8 + 4 + first_pos.len();
    let mut bad_cell = saved.clone();
    bad_cell[kind_offset] = 99;
    bad.push(bad_cell);
    for payload in bad {
        assert!(s.load(&payload).is_err());
        assert_eq!(s.save(), saved);
    }
}

#[test]
fn step_size_independent_determinism() {
    let reg = registry();
    let total = 2_508_000_u64;
    let mut single = shipping(&reg);
    single.advance(total, &ONLINE);

    let mut fixed = shipping(&reg);
    for _ in 0..(total / 1_000) {
        fixed.advance(1_000, &ONLINE);
    }

    let mut mixed = shipping(&reg);
    let chunks = [250_u64, 750, 333, 667, 1_500, 17, 983, 5_500];
    let (mut elapsed, mut idx) = (0_u64, 0_usize);
    while elapsed < total {
        let step = chunks[idx % chunks.len()].min(total - elapsed);
        mixed.advance(step, &ONLINE);
        elapsed += step;
        idx += 1;
    }

    assert_eq!(fixed.save(), single.save());
    assert_eq!(mixed.save(), single.save());
    assert_eq!(mixed.trap(p(31, 0, 0)), single.trap(p(31, 0, 0)));
    assert_eq!(mixed.dumped(), single.dumped());
}

#[test]
fn far_coord_64bit_isolation() {
    let reg = registry();
    let mut s = AntimatterSite::new(&reg, &NAMES);
    let (e, e_trap, e_pwr) = (
        p(FAR_BASE, 128, -FAR_BASE),
        p(FAR_BASE + 2, 128, -FAR_BASE),
        p(FAR_BASE + 3, 128, -FAR_BASE),
    );
    let (w, w_trap, w_pwr) = (
        p(-FAR_BASE, -64, FAR_BASE),
        p(-FAR_BASE - 2, -64, FAR_BASE),
        p(-FAR_BASE - 3, -64, FAR_BASE),
    );
    set(&mut s, &reg, e, Some("target"));
    set(&mut s, &reg, e_trap, Some("trap_large"));
    set(&mut s, &reg, e_pwr, Some("power"));
    set(&mut s, &reg, w, Some("target"));
    set(&mut s, &reg, w_trap, Some("trap_large"));
    set(&mut s, &reg, w_pwr, Some("power"));

    s.advance(1_200_000, &OnlyAt(e));
    assert_eq!(s.trap(e_trap).unwrap().stored, 2);
    assert_eq!(s.trap(w_trap).unwrap().stored, 0);
    assert!(s.has_near(e_trap, 2) && !s.has_near(w_trap, 1));

    let mut copy = AntimatterSite::new(&reg, &NAMES);
    copy.load(&s.save()).unwrap();
    assert_eq!(copy.trap(e_trap).unwrap().stored, 2);
    assert_eq!(copy.trap(w_trap).unwrap().stored, 0);
    assert_eq!(copy.save(), s.save());
}
