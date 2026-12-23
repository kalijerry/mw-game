//! `VeinMeta` 扩展字段 CRDT 合并律（交换/结合/幂等）与旧版 v1 勘测存档向后兼容测试。

use mw_save::{Persist, Writer};
use mw_survey::*;

fn vm(
    archetype: Option<u8>,
    strike_dir: Option<u8>,
    depth_band: Option<(i64, i64)>,
    grade_shell_summary: Option<[u8; 4]>,
) -> Option<VeinMeta> {
    Some(VeinMeta {
        archetype,
        strike_dir,
        depth_band,
        grade_shell_summary,
    })
}

fn rd(remaining: u32, at_ms: u64) -> Option<Reading> {
    Some(Reading { remaining, at_ms })
}

#[test]
fn vein_meta_merge_satisfies_commutativity_associativity_and_idempotency() {
    let entries = [
        Entry::default(),
        Entry {
            level: 1,
            reading: None,
            vein_meta: vm(Some(0), None, Some((20, 40)), None),
        },
        Entry {
            level: 2,
            reading: None,
            vein_meta: vm(Some(1), Some(3), Some((10, 35)), Some([20, 40, 30, 10])),
        },
        Entry {
            level: 3,
            reading: rd(500, 1000),
            vein_meta: vm(Some(2), Some(5), Some((15, 60)), Some([15, 35, 32, 18])),
        },
        Entry {
            level: 3,
            reading: rd(420, 1000),
            vein_meta: vm(None, Some(7), Some((5, 50)), Some([22, 36, 32, 10])),
        },
        Entry {
            level: 2,
            reading: rd(1, 9999),
            vein_meta: vm(Some(99), Some(12), Some((50, 10)), Some([50, 50, 50, 0])),
        },
    ];
    assert_eq!(
        merge_vein_meta(entries[5].vein_meta, entries[2].vein_meta),
        entries[2].vein_meta
    );
    assert_eq!(
        merge_vein_meta(entries[2].vein_meta, entries[5].vein_meta),
        entries[2].vein_meta
    );
    for a in &entries {
        assert_eq!(merge_entry(a, a), merge_entry(a, &Entry::default()));
        for b in &entries {
            assert_eq!(merge_entry(a, b), merge_entry(b, a));
            for c in &entries {
                assert_eq!(
                    merge_entry(&merge_entry(a, b), c),
                    merge_entry(a, &merge_entry(b, c))
                );
            }
        }
    }
}

#[test]
fn random_shuffled_replay_produces_identical_layer_and_hash() {
    let key = SiteKey {
        kind: SiteKind::Deposit,
        pos: [120, 28, -440],
    };
    let ops = [
        Entry {
            level: 1,
            reading: None,
            vein_meta: vm(Some(1), Some(2), Some((20, 36)), None),
        },
        Entry {
            level: 2,
            reading: None,
            vein_meta: vm(Some(1), Some(2), Some((12, 48)), Some([22, 36, 32, 10])),
        },
        Entry {
            level: 3,
            reading: rd(900, 5000),
            vein_meta: vm(Some(1), Some(2), Some((12, 48)), Some([18, 32, 32, 18])),
        },
        Entry {
            level: 1,
            reading: None,
            vein_meta: None,
        },
    ];
    let mut base = Layer::default();
    ops.iter().for_each(|&e| base.record(key, e));
    let mut rng = 0x517c_c1b7_2722_0a95u64;
    for _ in 0..32 {
        let mut ord = [0usize, 1, 2, 3];
        for i in (1..ord.len()).rev() {
            rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1);
            ord.swap(i, (rng >> 33) as usize % (i + 1));
        }
        let mut l = Layer::default();
        ord.into_iter().for_each(|i| l.record(key, ops[i]));
        assert_eq!((&l, l.layer_hash()), (&base, base.layer_hash()));
    }
}

#[test]
fn legacy_v1_save_and_scroll_upgrade_losslessly_with_none_meta() {
    let mut w = Writer::new();
    w.u8(1).u32(1).u64(42).u8(1).u32(1).u8(0);
    [10_i64, 24, -30].into_iter().for_each(|v| {
        w.u64(v as u64);
    });
    w.u8(3).u8(1).u32(777).u64(12_345);
    let mut save = SurveySave::default();
    save.load_state(&w.finish()).unwrap();
    let k = SiteKey {
        kind: SiteKind::Deposit,
        pos: [10, 24, -30],
    };
    let (level, reading, vein_meta) = {
        let e = save.layers[&42].get(&k).unwrap();
        (e.level, e.reading, e.vein_meta)
    };
    assert_eq!((level, reading, vein_meta), (3, rd(777, 12_345), None));
    let m = vm(Some(3), Some(4), Some((12, 52)), Some([20, 35, 30, 15])).unwrap();
    save.layers
        .get_mut(&42)
        .unwrap()
        .record_meta(k, 3, m, reading);
    let mut loaded = SurveySave::default();
    loaded.load_state(&save.save_state()).unwrap();
    assert_eq!(loaded, save);
    let scroll = loaded.layers[&42].to_scroll(99_999);
    assert_eq!(scroll[0], 2);
    let mut target = Layer::default();
    target.read_scroll(&scroll).unwrap();
    assert_eq!(target, loaded.layers[&42]);
}
