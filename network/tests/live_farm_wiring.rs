//! `network` 侧联机农牧接线契约集成测试。
//! 覆盖作物种植/生长/收获与畜牧饲养/产出同步、存档编解码往返、
//! 缺料/越界/未成熟/异常载荷拒收、游戏时间步长无关确定性及 64 位 [`Coord`] 远坐标确定性。
//! 无墙钟、无线程、无真实网络、无文件 I/O、无 `unsafe`。

use mw_coord::Coord;
use mw_mod_farm::{FarmModule, FarmSystem, Pos, FARM_ID};
use mw_mod_husbandry::{HusbandryModule, HusbandrySystem, HUSBANDRY_ID};
use mw_runtime::System;

const SEED: u64 = 20_261_230;
const FAR_A: [Coord; 3] = [1_000_000_000_000, 64, -900_000_000_000];
const FAR_B: [Coord; 3] = [-1_000_000_000_000, 64, 900_000_000_000];
const FAR_EDGE: [Coord; 3] = [Coord::MAX, -3, Coord::MIN];
const WHEAT_STAGE_MS: u64 = 60_000;
const WHEAT_MATURE_MS: u64 = WHEAT_STAGE_MS * 4;
const ANIMAL_CYCLE_MS: u64 = 600_000;

fn pos_arg([x, y, z]: [Coord; 3]) -> String {
    format!("{x},{y},{z}")
}

fn new_farm(seed: u64) -> FarmSystem {
    FarmModule::system(seed).expect("初始化农田系统")
}

fn new_husbandry(seed: u64) -> HusbandrySystem {
    HusbandryModule::system(seed).expect("初始化畜牧系统")
}

fn farm_cmd(farm: &mut FarmSystem, now: u64, line: &str) -> Result<Vec<u8>, String> {
    farm.command(now, line.as_bytes())
}

fn husb_cmd(husb: &mut HusbandrySystem, now: u64, line: &str) -> Result<Vec<u8>, String> {
    husb.command(now, line.as_bytes())
}

#[test]
fn farm_crop_growth_harvest_sync_and_codec_roundtrip() {
    let mut farm = new_farm(SEED);
    assert_eq!(farm.name(), FARM_ID);
    let far_a = pos_arg(FAR_A);

    farm_cmd(&mut farm, 0, "weather 2 1 on").unwrap();
    farm_cmd(&mut farm, 0, &format!("till {far_a}")).unwrap();
    farm_cmd(&mut farm, 0, &format!("plant {far_a} base:crop_wheat")).unwrap();

    // 刚种植未成熟，收获必须被拒收。
    assert!(farm_cmd(&mut farm, 10_000, &format!("harvest {far_a}")).is_err());

    // 经保存与恢复后，远坐标作物阶段与气候状态保持一致。
    let saved = farm.save();
    let mut restored = new_farm(SEED)
        .restore(farm.version(), &saved)
        .expect("恢复农田快照");
    assert_eq!(restored.snapshot(), farm.snapshot());

    // 推进至完全成熟后收获并按件取货。
    farm_cmd(&mut restored, WHEAT_MATURE_MS, "weather 2 1 on").unwrap();
    farm_cmd(&mut restored, WHEAT_MATURE_MS, &format!("harvest {far_a}")).unwrap();
    let after = restored.snapshot();
    let produced = after
        .outputs
        .get("base:produce_wheat")
        .copied()
        .expect("收获后应产出小麦");
    assert!(produced >= 1);

    farm_cmd(
        &mut restored,
        WHEAT_MATURE_MS,
        &format!("take base:produce_wheat {produced}"),
    )
    .unwrap();
    assert!(!restored
        .snapshot()
        .outputs
        .contains_key("base:produce_wheat"));
}

#[test]
fn farm_rejects_shortage_out_of_bounds_immature_and_bad_payloads() {
    let mut farm = new_farm(SEED);
    let far_a = pos_arg(FAR_A);

    // 非 UTF-8、未知命令与参数格式错误。
    assert!(farm.command(0, &[0xFF, 0xFE]).is_err());
    assert!(farm_cmd(&mut farm, 0, "unknown_op").is_err());
    assert!(farm_cmd(&mut farm, 0, "till 1,2").is_err());
    assert!(farm_cmd(&mut farm, 0, "till not_a_coord").is_err());

    // 越界气候与越界性状。
    assert!(farm_cmd(&mut farm, 0, "weather 5 1 on").is_err());
    assert!(farm_cmd(&mut farm, 0, "weather 2 3 on").is_err());
    assert!(farm_cmd(&mut farm, 0, "weather 2 1 maybe").is_err());
    assert!(farm_cmd(
        &mut farm,
        0,
        &format!("plant {far_a} base:crop_wheat 99 1 1")
    )
    .is_err());

    // 未知作物、重复开垦、空地块撤销/收获/施肥。
    assert!(farm_cmd(&mut farm, 0, &format!("plant {far_a} base:crop_unknown")).is_err());
    assert!(farm_cmd(&mut farm, 0, &format!("untill {far_a}")).is_err());
    assert!(farm_cmd(&mut farm, 0, &format!("harvest {far_a}")).is_err());
    assert!(farm_cmd(&mut farm, 0, &format!("feed {far_a}")).is_err());
    farm_cmd(&mut farm, 0, &format!("till {far_a}")).unwrap();
    assert!(farm_cmd(&mut farm, 0, &format!("till {far_a}")).is_err());

    // 种植后未成熟收获与缺货取物拒收。
    farm_cmd(&mut farm, 100, &format!("plant {far_a} base:crop_wheat")).unwrap();
    assert!(farm_cmd(&mut farm, 100 + WHEAT_STAGE_MS, &format!("harvest {far_a}")).is_err());
    assert!(farm_cmd(&mut farm, 100, "take base:produce_wheat 1").is_err());

    // 控制器非法档位拒收；温室非空时禁换控制器。
    assert!(farm_cmd(&mut farm, 100, "controller 5").is_err());
    farm_cmd(&mut farm, 100, "greenhouse 0 base:crop_wheat 1").unwrap();
    assert!(farm_cmd(&mut farm, 100, "controller 4").is_err());

    // 时钟倒退拒收。
    assert!(farm_cmd(&mut farm, 99, "weather 2 1 on").is_err());

    // 异常载荷与未知版本恢复拒收。
    let valid = farm.save();
    let mut bad_tail = valid.clone();
    bad_tail.push(0xAA);
    assert!(farm.restore(99, &valid).is_err());
    assert!(farm.restore(farm.version(), &[]).is_err());
    assert!(farm
        .restore(farm.version(), &valid[..valid.len() - 1])
        .is_err());
    assert!(farm.restore(farm.version(), &bad_tail).is_err());
}

#[test]
fn farm_and_husbandry_clocks_are_step_size_independent() {
    // 露天作物：整步推进与分段不等步长推进应得出完全一致的快照。
    let (mut f_whole, mut f_split) = (new_farm(SEED), new_farm(SEED));
    let far_a = pos_arg(FAR_A);
    for f in [&mut f_whole, &mut f_split] {
        farm_cmd(f, 0, "weather 2 1 on").unwrap();
        farm_cmd(f, 0, &format!("till {far_a}")).unwrap();
        farm_cmd(f, 0, &format!("plant {far_a} base:crop_wheat")).unwrap();
    }
    // 零步推进不改变状态。
    let before = f_whole.snapshot();
    farm_cmd(&mut f_whole, 0, "weather 2 1 on").unwrap();
    assert_eq!(f_whole.snapshot(), before);

    farm_cmd(&mut f_whole, WHEAT_MATURE_MS, "weather 2 1 on").unwrap();
    for t in [17_500_u64, 60_000, 123_456, 239_999, WHEAT_MATURE_MS] {
        farm_cmd(&mut f_split, t, "weather 2 1 on").unwrap();
    }
    assert_eq!(f_whole.snapshot(), f_split.snapshot());

    // 畜牧栏：整步与分段推进应得出完全一致的饲料消耗、产出与可用容量。
    let (mut h_whole, mut h_split) = (new_husbandry(SEED), new_husbandry(SEED));
    assert_eq!(h_whole.name(), HUSBANDRY_ID);
    for h in [&mut h_whole, &mut h_split] {
        husb_cmd(h, 0, "adult dairy").unwrap();
        husb_cmd(h, 0, "feed 240").unwrap();
    }
    husb_cmd(&mut h_whole, 300_000, "capacity 512").unwrap();
    for t in [50_000_u64, 150_000, 299_999, 300_000] {
        husb_cmd(&mut h_split, t, "capacity 512").unwrap();
    }
    assert_eq!(h_whole.snapshot(), h_split.snapshot());
    assert!(
        !h_whole.snapshot().outputs.is_empty(),
        "一个周期后家畜栏应产生产物"
    );
}

#[test]
fn husbandry_sync_roundtrip_and_reject_invalid_ops() {
    let mut husb = new_husbandry(SEED);

    // 入栏前投喂、未知物种、异常取货与非法容量均应拒收。
    assert!(husb.command(0, &[0xFF]).is_err());
    assert!(husb_cmd(&mut husb, 0, "feed 120").is_err());
    assert!(husb_cmd(&mut husb, 0, "adult unknown").is_err());
    assert!(husb_cmd(&mut husb, 0, "take base:egg 1").is_err());

    husb_cmd(&mut husb, 0, "adult fowl").unwrap();
    husb_cmd(&mut husb, 0, "feed 240").unwrap();
    husb_cmd(&mut husb, ANIMAL_CYCLE_MS, "capacity 512").unwrap();

    let snap = husb.snapshot();
    assert_eq!(snap.adult.as_deref(), Some("base:animal_fowl"));
    let (item, count) = snap
        .outputs
        .iter()
        .next()
        .map(|(k, v)| (k.clone(), *v))
        .expect("家畜栏产物");
    assert!(count >= 1);

    // 保存/恢复往返保持快照一致，且拒收损坏载荷。
    let saved = husb.save();
    let mut restored = new_husbandry(0)
        .restore(husb.version(), &saved)
        .expect("恢复畜牧快照");
    assert_eq!(restored.snapshot(), snap);
    assert!(husb.restore(99, &saved).is_err());
    assert!(husb.restore(husb.version(), &[]).is_err());
    assert!(husb
        .restore(husb.version(), &saved[..saved.len() - 1])
        .is_err());

    // 越界取货与过低容量拒收，合法取货清空产物并释放对应容量（在途周期仍保留 1 槽预留）。
    assert!(husb_cmd(&mut restored, ANIMAL_CYCLE_MS, &format!("take {item} 0")).is_err());
    assert!(husb_cmd(
        &mut restored,
        ANIMAL_CYCLE_MS,
        &format!("take {item} {}", count + 1)
    )
    .is_err());
    assert!(husb_cmd(&mut restored, ANIMAL_CYCLE_MS, "capacity 0").is_err());
    husb_cmd(
        &mut restored,
        ANIMAL_CYCLE_MS,
        &format!("take {item} {count}"),
    )
    .unwrap();
    assert!(restored.snapshot().outputs.is_empty());
    assert_eq!(restored.snapshot().free, snap.free + count);
}

#[test]
fn far_coord64_positions_stay_exact_and_isolated_across_codec() {
    let mut farm = new_farm(SEED);
    for raw in [FAR_A, FAR_B, FAR_EDGE] {
        let p = Pos::new(raw[0], raw[1], raw[2]);
        assert_eq!((p.x, p.y, p.z), (raw[0], raw[1], raw[2]));
        assert_eq!(p.as_slot(), None);
    }

    let (arg_a, arg_b, arg_e) = (pos_arg(FAR_A), pos_arg(FAR_B), pos_arg(FAR_EDGE));
    let (pa, pb, pe) = (
        Pos::new(FAR_A[0], FAR_A[1], FAR_A[2]),
        Pos::new(FAR_B[0], FAR_B[1], FAR_B[2]),
        Pos::new(FAR_EDGE[0], FAR_EDGE[1], FAR_EDGE[2]),
    );

    farm_cmd(&mut farm, 0, "weather 2 1 on").unwrap();
    farm_cmd(&mut farm, 0, &format!("till {arg_a}")).unwrap();
    farm_cmd(&mut farm, 0, &format!("plant {arg_a} base:crop_wheat")).unwrap();
    farm_cmd(&mut farm, 0, &format!("till {arg_b}")).unwrap();
    farm_cmd(&mut farm, 0, &format!("till {arg_e}")).unwrap();
    farm_cmd(&mut farm, 0, &format!("plant {arg_e} base:crop_carrot")).unwrap();

    let saved = farm.save();
    let restored = new_farm(SEED)
        .restore(farm.version(), &saved)
        .expect("远坐标恢复");
    let snap = restored.snapshot();
    assert_eq!(snap.plots.len(), 2);
    assert_eq!(
        snap.plots.get(&pa).map(|c| c.id.as_str()),
        Some("base:crop_wheat")
    );
    assert_eq!(
        snap.plots.get(&pe).map(|c| c.id.as_str()),
        Some("base:crop_carrot")
    );
    assert!(snap.tilled.contains_key(&pb));
    assert!(!snap.plots.contains_key(&pb));
}
