//! 掉落域 v2：暂存差量编码、确定性与 v1 迁移。

mod common;

use common::*;
use mw_drops::Drops;
use mw_mod_drops::*;
use mw_runtime::action::*;
use mw_runtime::{System, Writer};

#[test]
fn stage_round_trips_and_rejects_garbage() {
    let mut s = sys();
    run(&mut s, &spawn(painted("stone", 4), 70, [1.0, 1.0, 1.0])).unwrap();
    let id = s.iter().next().unwrap().id;
    let mut stage = DropsStage::default();
    for intent in [take(id, 5), spawn(painted("gear", 3), 17, [0.5; 3])] {
        let c = check(&s, &intent).unwrap();
        DropsDomain::apply(&s as &dyn DropsRead, &mut stage, &c.plan).unwrap();
    }
    let bytes = stage.encode();
    assert_eq!(DropsStage::decode(&bytes).unwrap(), stage);
    assert_eq!(DropsStage::decode(&bytes).unwrap().encode(), bytes);
    assert!(DropsStage::default().is_empty() && !stage.is_empty());
    for cut in 0..bytes.len() {
        assert!(DropsStage::decode(&bytes[..cut]).is_err());
    }
    let mut extra = bytes.clone();
    extra.push(0);
    assert!(DropsStage::decode(&extra).is_err());
}

fn script(steps: usize) -> (Vec<u8>, Vec<u64>) {
    let mut s = sys();
    let mut ids = Vec::new();
    run(&mut s, &spawn(plain("stone"), 130, [1.0, 2.0, 1.0])).unwrap();
    run(&mut s, &spawn(painted("gear", 2), 5, [1.1, 2.0, 1.0])).unwrap();
    for _ in 0..steps {
        s.step(1.0 / steps as f32, &FlatGround(0), &|i| {
            if i == 0 {
                64
            } else {
                16
            }
        });
    }
    for d in s.iter() {
        ids.push(d.id);
    }
    let first = ids[0];
    run(&mut s, &take(first, 9)).unwrap();
    (s.save(), ids)
}

#[test]
fn ids_and_bytes_are_deterministic_across_runs_and_step_sizes() {
    assert_eq!(script(50), script(50));
    assert_eq!(script(50).1, script(100).1);
}

#[test]
fn v1_state_migrates_to_v2_and_keeps_every_drop() {
    let mut old = Drops::new();
    old.spawn([1.0, 1.0, 1.0], [0.0; 3], 0, 12, 0.0);
    old.spawn([4.0, 1.0, 4.0], [0.0; 3], 1, 3, 0.0);
    let mut inner = old.to_bytes();
    inner[8..16].copy_from_slice(&1u64.to_le_bytes());
    inner[16 + 40..16 + 48].copy_from_slice(&0u64.to_le_bytes());
    let mut w = Writer::new();
    w.u64(100)
        .u32(0)
        .u32(64)
        .u64(15)
        .u64(0)
        .u32(0)
        .bytes(&inner)
        .u32(1)
        .u32(0)
        .u32(2);
    let v1 = w.finish();
    let target = sys();
    let migrated = target.restore(1, &v1).unwrap();
    let list: Vec<_> = migrated.iter().collect();
    assert_eq!((list.len(), count_all(&migrated)), (2, 15));
    assert!(list.iter().all(|d| d.id != 0 && d.data.is_empty()));
    assert_eq!(list[0].key, "stone");
    assert_eq!(list[1].key, "gear");
    // 迁移后以 v2 重存，再读回得到同样的状态。
    let v2 = migrated.save();
    let again = target.restore(2, &v2).unwrap();
    assert_eq!(again.save(), v2);
    assert_eq!(
        migrated
            .snapshot()
            .drops
            .iter()
            .map(|d| d.id)
            .collect::<Vec<_>>(),
        again
            .snapshot()
            .drops
            .iter()
            .map(|d| d.id)
            .collect::<Vec<_>>()
    );
    // 数据与键在 v2 中保留。
    let mut s = sys();
    run(&mut s, &spawn(painted("gear", 7), 2, [1.0; 3])).unwrap();
    let back = target.restore(2, &s.save()).unwrap();
    let d = back.iter().next().unwrap();
    assert_eq!(
        (d.key.as_str(), d.data.clone()),
        ("gear", painted("gear", 7).data)
    );
}
