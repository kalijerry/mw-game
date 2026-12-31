//! 跨模块接线集成测试：编解码拒收、预留周期切换、饲养栏边界与粗细步长确定性。

use mw_genome::{Capacity, Climate, Dec, Enc, Gene, Genome, SiteView, Space, ACC_UNIT};
use mw_husbandry::bio_creature_yield::{pen_wild_herd, sampled_archive, sim_pod_def, Livestock};
use mw_husbandry::{
    AnimalDef, Archive, BeeRules, Drop, Hive, Mods, Pen, PenErr, PenEvent, PenStall, Pod, PodDef,
    PodIo, PodStall, Queen, Trough, BEE_DATA,
};

struct TestIo {
    power: u32,
    cap: Capacity,
    medium: u32,
    taken: u32,
}

impl Default for TestIo {
    fn default() -> Self {
        Self {
            power: 128,
            cap: Capacity(1000),
            medium: 600,
            taken: 0,
        }
    }
}

impl SiteView for TestIo {
    fn climate(&self) -> Climate {
        Climate { temp: 2, humid: 1 }
    }
    fn block_within(&self, _: &str, _: u8) -> bool {
        false
    }
    fn fluid_micro(&self, _: &str) -> u32 {
        0
    }
    fn region(&self) -> &str {
        "plain"
    }
}

impl PodIo for TestIo {
    fn power_w(&self) -> u32 {
        self.power
    }
    fn space(&self) -> &dyn Space {
        &self.cap
    }
    fn take_medium(&mut self, _: &str, micro: u32) -> bool {
        if self.medium < micro {
            return false;
        }
        self.medium -= micro;
        self.taken += micro;
        true
    }
}

fn queen(species: u16, work: u16) -> Queen {
    let g = Genome {
        genes: [species, work, 1, 1, 1, 1].map(Gene::pure).to_vec(),
        identified: 0,
    };
    Queen {
        genome: g.clone(),
        mate: g,
    }
}

#[test]
fn codecs_reject_corrupt_or_inconsistent_records() {
    let mut e = Enc::new();
    e.u8(2);
    let bad_ver = e.finish();
    assert!(Pod::decode(&mut Dec::new(&bad_ver)).is_err());
    assert!(Trough::decode(&mut Dec::new(&bad_ver)).is_err());
    assert!(Pen::decode(&mut Dec::new(&bad_ver)).is_err());
    assert!(Hive::decode(&mut Dec::new(&bad_ver)).is_err());

    let pod_bad = |f: fn(&mut Enc)| {
        let mut e = Enc::new();
        f(&mut e);
        assert!(Pod::decode(&mut Dec::new(&e.finish())).is_err());
    };
    // running=true 且 paid=None / running=false 且 progress!=0 / progress > at / 非法布尔
    pod_bad(|e| {
        e.u8(1).u64(100).u64(10).u8(1).u8(0).u8(0).u32(0);
    });
    pod_bad(|e| {
        e.u8(1).u64(100).u64(10).u8(0).u8(0).u8(0).u32(0);
    });
    pod_bad(|e| {
        e.u8(1).u64(10).u64(20).u8(1).u8(0).u8(1).str("a").u32(0);
    });
    pod_bad(|e| {
        e.u8(1).u64(0).u64(0).u8(2).u8(0).u8(0).u32(0);
    });
    // 累积器余量越界与重复键
    pod_bad(|e| {
        e.u8(1).u64(0).u64(0).u8(0).u8(0).u8(0).u32(1).str("k");
        e.u32(ACC_UNIT as u32);
    });
    pod_bad(|e| {
        e.u8(1).u64(0).u64(0).u8(0).u8(0).u8(0).u32(2);
        e.str("x").u32(1).str("x").u32(2);
    });

    // Trough: 重复饲料键
    let mut e = Enc::new();
    e.u8(1).u32(2).str("hay").u32(10).str("hay").u32(20);
    assert!(Trough::decode(&mut Dec::new(&e.finish())).is_err());

    // Pen: 超容量与未知阶段
    let mut e = Enc::new();
    e.u8(1).u32(4).u32(2);
    assert!(Pen::decode(&mut Dec::new(&e.finish())).is_err());
    let mut e = Enc::new();
    e.u8(1).u32(4).u32(1).u16(0).u8(6).u64(0).u32(0);
    assert!(Pen::decode(&mut Dec::new(&e.finish())).is_err());

    // Hive: 非工业蜂箱携带模组
    let mut e = Enc::new();
    e.u8(1).u64(1).u64(0).u8(0).u8(1).u8(0).u8(0).u8(0).u8(0);
    e.u32(0).u64(0).u8(0).u32(0).u64(0).u8(0).u32(0).u8(0);
    assert!(Hive::decode(&mut Dec::new(&e.finish())).is_err());

    // Hive: decode_for 拒绝 progress >= rules.cycle_ms 与非法基因表 kind
    let rules = BeeRules::from_json(BEE_DATA).unwrap();
    let mut e = Enc::new();
    e.u8(1).u64(1).u64(0).u8(0).u8(0).u8(0).u8(0).u8(0).u8(0);
    e.u32(1).u64(u64::from(rules.cycle_ms) + 1).u8(1);
    e.u32(rules.cycle_ms).u64(0).u8(0).u32(0).u8(1);
    e.str(r#"{"kind":"other","loci":[]}"#);
    let bad_hive = e.finish();
    assert!(Hive::decode(&mut Dec::new(&bad_hive)).is_err());
    let mut log = mw_genome::RewriteLog::default();
    let fb = mw_genome::Fallbacks::default();
    assert!(Hive::decode_for(&mut Dec::new(&bad_hive), &rules, &fb, &mut log).is_err());
}

#[test]
fn pod_reserved_cycle_finishes_original_archive_after_switch() {
    let def: PodDef = sim_pod_def();
    let drop_of = |item: &str| Drop {
        item: item.into(),
        rate_milli: 1000,
        simulable: true,
    };
    let archives: [Archive; 2] = [
        sampled_archive("alpha", vec![drop_of("base:bone_shard")]),
        sampled_archive("beta", vec![drop_of("base:silk_thread")]),
    ];
    let mut pod = Pod::new();
    let mut io = TestIo {
        medium: 60,
        cap: Capacity(0),
        ..TestIo::default()
    };
    // 无档案与缺失档案停滞
    assert_eq!(
        pod.advance_to(1_000, &def, &archives, &mut io).stall,
        Some(PodStall::NoArchive)
    );
    pod.set_archive(Some("missing".into()));
    assert_eq!(
        pod.advance_to(2_000, &def, &archives, &mut io).stall,
        Some(PodStall::NoArchive)
    );

    // 预留 alpha 周期后因空间受阻，此时切换目标档案为 beta
    pod.set_archive(Some("alpha".into()));
    assert!(matches!(
        pod.advance_to(3_000, &def, &archives, &mut io).stall,
        Some(PodStall::Space(_))
    ));
    assert_eq!(io.taken, 30);
    pod.set_archive(Some("beta".into()));
    io.cap = Capacity(10);
    let first = pod.advance_to(33_000, &def, &archives, &mut io);
    assert_eq!(first.produced, vec![("base:bone_shard".to_owned(), 1)]);
    assert_eq!(io.taken, 30);

    // 下一周期才切换为 beta
    let second = pod.advance_to(63_000, &def, &archives, &mut io);
    assert_eq!(second.produced, vec![("base:silk_thread".to_owned(), 1)]);
    assert_eq!(io.taken, 60);

    // 培养基耗尽后停滞且不耗电
    let third = pod.advance_to(93_000, &def, &archives, &mut io);
    assert_eq!(third.power_ms, 0);
    assert_eq!(
        third.stall,
        Some(PodStall::Medium {
            item: def.medium_item.clone(),
            missing_micro: def.medium_micro,
        })
    );
}

#[test]
fn pen_breeding_cull_and_space_stall_preserve_consistency() {
    let defs: Vec<AnimalDef> = vec![
        Livestock::Dairy.def(600_000, 1_200_000),
        Livestock::Fleece.def(600_000, 1_200_000),
    ];
    let mut pen = Pen::new(16);
    assert_eq!(pen.max_species(), None);
    pen_wild_herd(&mut pen, 0, 0).unwrap();
    pen_wild_herd(&mut pen, 0, 0).unwrap();
    assert_eq!(pen.max_species(), Some(0));

    // 饲料不足两份时拒绝繁殖且不扣食槽
    let mut trough = Trough([("base:fodder".to_owned(), 200)].into());
    assert_eq!(
        pen.start_breeding(0, 0, &defs, &mut trough),
        Err(PenErr::Feed { missing_micro: 40 })
    );
    assert_eq!(trough.0["base:fodder"], 200);
    assert_eq!(pen.occupied(), 2);

    // 补足后成功繁殖并推进；空间不足时停滞且不丢饲料
    trough.0.insert("base:fodder".into(), 600);
    pen.start_breeding(0, 0, &defs, &mut trough).unwrap();
    assert_eq!(trough.0["base:fodder"], 360);
    assert_eq!(pen.occupied(), 3);

    let stalled = pen.advance_to(300_000, &defs, &mut trough, 100, &Capacity(0));
    assert!(stalled.iter().any(|e| matches!(
        e,
        PenEvent::Paused {
            why: PenStall::Space(_),
            ..
        }
    )));
    // 未知物种淘汰无副作用；妊娠个体不受成年淘汰影响
    assert!(pen.cull_to(99, 0, &defs).is_empty());
    pen_wild_herd(&mut pen, 1, 300_000).unwrap();
    assert_eq!(pen.max_species(), Some(1));
    assert_eq!(pen.cull_to(0, 1, &defs).len(), 0);
    // 恢复空间后从新截止时间起算，下一个周期 600_000 产出鲜奶
    assert!(pen
        .advance_to(300_000, &defs, &mut trough, 100, &Capacity(10))
        .is_empty());
    let resumed = pen.advance_to(600_000, &defs, &mut trough, 100, &Capacity(10));
    assert!(resumed
        .iter()
        .any(|e| matches!(e, PenEvent::Produced { item, .. } if item == "base:milk")));
}

#[test]
fn coarse_and_fine_steps_with_save_roundtrip_match() {
    let defs = vec![Livestock::Dairy.def(600_000, 1_200_000)];
    let mut coarse = Pen::new(8);
    pen_wild_herd(&mut coarse, 0, 0).unwrap();
    let mut fine = coarse.clone();
    let mut t_coarse = Trough([("base:fodder".to_owned(), 480)].into());
    let mut t_fine = t_coarse.clone();

    let ev_coarse = coarse.advance_to(1_200_000, &defs, &mut t_coarse, 100, &Capacity(100));
    let mut ev_fine = Vec::new();
    for step in [150_000, 300_000, 450_000, 750_000, 1_200_000] {
        ev_fine.extend(fine.advance_to(step, &defs, &mut t_fine, 100, &Capacity(100)));
        let mut e = Enc::new();
        fine.encode(&mut e);
        t_fine.encode(&mut e);
        let bytes = e.finish();
        let mut d = Dec::new(&bytes);
        fine = Pen::decode(&mut d).unwrap();
        t_fine = Trough::decode(&mut d).unwrap();
        d.finish().unwrap();
    }
    assert_eq!(ev_coarse, ev_fine);
    assert_eq!(coarse, fine);
    assert_eq!(t_coarse, t_fine);

    // 蜂箱在工业模组下往返编码一致
    let rules = BeeRules::from_json(BEE_DATA).unwrap();
    let mut h = Hive::industrial(
        7,
        42,
        Mods {
            yield_n: 1,
            looped: true,
            ..Mods::default()
        },
    )
    .unwrap();
    h.insert_queen(queen(0, 1), &rules).unwrap();
    let mut e = Enc::new();
    h.encode(&mut e);
    let raw = e.finish();
    let mut d = Dec::new(&raw);
    let loaded = Hive::decode(&mut d).unwrap();
    d.finish().unwrap();
    assert_eq!(loaded, h);
}
