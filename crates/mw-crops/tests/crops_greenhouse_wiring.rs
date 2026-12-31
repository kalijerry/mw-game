//! `mw-crops` 核心规则接线集成测试：杂交、温室诊断与奖励收获、雨水/延后、
//! `Phase::Beyond`、编解码拒收与 64 位远坐标 `Coord` 确定性。

mod common;
use common::*;
use mw_coord::Coord;
use mw_crops::*;
use mw_genome::{Capacity, Climate, Dec, Enc, SeqRoller, SiteView, ACC_UNIT};

const PLAIN: Traits = Traits {
    growth: 0,
    fruit: 0,
    resist: 0,
};

struct HillsSite;
impl SiteView for HillsSite {
    fn climate(&self) -> Climate {
        TEMPERATE
    }
    fn block_within(&self, _: &str, _: u8) -> bool {
        false
    }
    fn fluid_micro(&self, _: &str) -> u32 {
        0
    }
    fn region(&self) -> &str {
        "hills"
    }
}

fn wet_env() -> PlotEnv<'static> {
    PlotEnv {
        climate: TEMPERATE,
        watered: true,
        below2: None,
    }
}

fn enc_plot(crop: u16, stage: u8, at: u64, phase: u8, rem: u32, block: u8) -> Vec<u8> {
    let mut e = Enc::new();
    e.u8(1).u16(crop).u8(1).u8(1).u8(1).u8(stage);
    e.u64(at).u8(phase).u32(rem).u8(block);
    e.finish()
}

#[test]
fn cross_dedups_pos_id_caps_at_four_and_is_order_independent() {
    let t = table();
    let p = |pos_id, crop, growth| Mature {
        pos_id,
        crop,
        traits: Traits {
            growth,
            fruit: 6,
            resist: 5,
        },
    };
    let (a, b, c, d) = (p(10, 0, 8), p(20, 1, 8), p(30, 0, 6), p(40, 1, 10));

    // 相同 pos_id 去重后不足 2 株，不消耗随机源。
    let mut r = SeqRoller::new(&[0]);
    assert_eq!(try_cross(&t, &[a, a], &HillsSite, &mut r), None);
    assert_eq!(r.left(), 1);

    // 4 株成熟邻株的基础杂交概率封顶为 2000（万分比）：2000 未命中，1999 命中。
    let mut miss = SeqRoller::new(&[2000]);
    assert_eq!(try_cross(&t, &[a, b, c, d], &HillsSite, &mut miss), None);
    assert_eq!(miss.left(), 0);

    // 打乱邻株顺序后结果与消耗一致；双亲长势同为 8 时锁定为 8。
    let seq = [1999, 0, 0, 799, 0, 7000, 1499];
    let (mut r1, mut r2) = (SeqRoller::new(&seq), SeqRoller::new(&seq));
    let out1 = try_cross(&t, &[a, b, c, d], &HillsSite, &mut r1);
    let out2 = try_cross(&t, &[d, c, b, a], &HillsSite, &mut r2);
    assert_eq!(out1, out2);
    assert_eq!(
        out1,
        Some(Offspring {
            crop: t.index("emmer").unwrap(),
            traits: Traits {
                growth: 8,
                fruit: 7,
                resist: 4
            },
        })
    );
    assert_eq!((r1.left(), r2.left()), (0, 0));
}

#[test]
fn greenhouse_diagnostics_bonus_and_replant_wiring() {
    let t = table();
    let ore = t.index("ore_iron").unwrap();
    let mut gh = Greenhouse::new(3);
    gh.set_slot(0, 0, PLAIN, 1, 0).unwrap();
    gh.set_slot(1, ore, SEED, 1, 0).unwrap();
    gh.set_shift(1, 0).unwrap();
    assert_eq!((gh.shift(), gh.tier()), ((1, 0), 3));

    // 缺水、缺肥、缺基质、温偏高与输出空间不足同时反映在只读诊断中。
    let empty = GhStock::default();
    let hot = TEMPERATE.shifted(2, 0);
    let diag = gh.diagnostics(hot, &empty, &t, 100, 25, &Capacity(0));
    assert_eq!(diag.len(), 2);
    assert!(!diag[0].stalled && !diag[0].capped && diag[0].yield_percent == 125);
    for cond in [
        GhCondition::Water,
        GhCondition::Nutrient,
        GhCondition::TempHigh,
        GhCondition::OutputSpace,
    ] {
        assert!(diag[0].conditions.contains(&cond));
    }
    assert!(diag[1].conditions.contains(&GhCondition::Substrate));
    assert!(diag[1].capped && diag[1].yield_percent == 205);

    // yield_bonus_points = 25 推进 1 株基础小麦一轮：1500 * 125% = 1.875 件。
    gh.set_shift(0, 0).unwrap();
    gh.set_substrate(1, Some("base:ore_iron")).unwrap();
    let mut stock = GhStock {
        fertilizer: 4,
        water_micro: 200,
        warm_ml: 0,
    };
    let ev = gh.advance_with_bonus(240_000, TEMPERATE, &mut stock, &t, 100, 25, &Capacity(10));
    let harvests: Vec<_> = ev
        .iter()
        .filter_map(|e| match *e {
            GhEvent::Harvest { slot, at_ms, items } => Some((slot, at_ms, items)),
            GhEvent::Blocked { .. } => None,
        })
        .collect();
    assert_eq!(harvests, [(1, 171_432, 1), (0, 240_000, 1)]);
    assert_eq!(gh.remainder(0), Some(87_500));

    // 重种同作物保留余数，换种不同作物清空余数但保留槽位基质。
    gh.set_slot(0, 0, PLAIN, 1, 240_000).unwrap();
    assert_eq!(gh.remainder(0), Some(87_500));
    gh.set_slot(1, 0, PLAIN, 1, 240_000).unwrap();
    assert_eq!(gh.remainder(1), Some(0));
    gh.set_slot(1, ore, PLAIN, 1, 240_000).unwrap();
    let ok = gh.diagnostics(TEMPERATE, &stock, &t, 100, 0, &Capacity(10));
    assert!(!ok[1].conditions.contains(&GhCondition::Substrate));
}

#[test]
fn plot_rain_defer_and_beyond_clock_are_deterministic() {
    let t = table();
    let dry = PlotEnv {
        watered: false,
        ..wet_env()
    };
    let rain = |at: u64| {
        let p = at % 120_000;
        if p < 60_000 {
            (true, at + 59_999 - p)
        } else {
            (false, at + 119_999 - p)
        }
    };
    let run = |steps: &[u64]| {
        let (mut plot, mut soil) = (Plot::plant(0, PLAIN, 0), Soil { nutrient: 10 });
        for &now in steps {
            plot.advance_with_rain(now, &t, &mut soil, &dry, 100, rain);
        }
        (plot, soil)
    };
    let coarse = run(&[420_000]);
    let fine = run(&[10_000, 59_999, 60_000, 119_999, 120_000, 240_000, 420_000]);
    assert_eq!(coarse, fine);
    assert_eq!(
        (coarse.0.state(), coarse.1.nutrient),
        (PlotState::Mature, 6)
    );

    // 收获时养分不足仍返回 Harvest 事件并立即进入 Blocked。
    let (mut plot, mut empty) = (coarse.0, Soil { nutrient: 0 });
    let ev = plot.harvest(420_000, &t, &mut empty, &wet_env(), 100);
    assert!(matches!(
        ev,
        Some(PlotEvent::Harvest {
            at_ms: 420_000,
            items: 1,
            discarded: 0
        })
    ));
    let blocked = PlotState::Blocked(Block::Nutrient { need: 1, have: 0 });
    assert_eq!(plot.state(), blocked);

    // defer_by 顺延不扣养分；临近 u64::MAX 进入 Beyond 后可安全推进与往返编码。
    let growing = |due_ms| PlotState::Growing { stage: 1, due_ms };
    let mut far = Plot::plant(0, PLAIN, u64::MAX - 10);
    far.defer_by(5);
    assert_eq!(far.state(), growing(u64::MAX - 5));
    let mut soil = Soil { nutrient: 10 };
    assert!(far
        .advance_to(u64::MAX, &t, &mut soil, &wet_env(), 100, true)
        .is_empty());
    assert_eq!(far.state(), growing(u64::MAX));
    far.defer_by(100);
    let mut e = Enc::new();
    far.encode(&mut e);
    let bytes = e.finish();
    let mut d = Dec::new(&bytes);
    assert_eq!(Plot::decode(&mut d).unwrap(), far);
    d.finish().unwrap();
}

#[test]
fn codec_rejects_corrupt_soil_plot_greenhouse_and_stock_records() {
    let bad_ver = [2u8, 0, 0, 0, 0];
    assert!(Soil::decode(&mut Dec::new(&bad_ver)).is_err());
    assert!(Plot::decode(&mut Dec::new(&bad_ver)).is_err());
    assert!(Greenhouse::decode(&mut Dec::new(&bad_ver)).is_err());
    assert!(GhStock::decode(&mut Dec::new(&bad_ver)).is_err());

    let mut e = Enc::new();
    e.u8(1).u32(101);
    assert!(Soil::decode(&mut Dec::new(&e.finish())).is_err());

    let unit = ACC_UNIT as u32;
    for raw in [
        enc_plot(0, 1, 100, 3, 0, 0),
        enc_plot(0, 1, 100, 0, unit, 0),
        enc_plot(0, 0, 100, 0, 0, 0),
        enc_plot(256, 1, 100, 0, 0, 0),
        enc_plot(0, 1, 100, 1, 0, 3),
        enc_plot(0, 1, 100, 0, 0, 9),
    ] {
        assert!(Plot::decode(&mut Dec::new(&raw)).is_err());
    }

    let mut bad_tier = Enc::new();
    bad_tier.u8(1).u8(2).u8(0).u8(0).u32(0);
    let mut bad_pool = Enc::new();
    bad_pool.u8(1).u8(3).u8(0).u8(0).u32(100);
    let mut bad_count = Enc::new();
    bad_count.u8(1).u8(3).u8(0).u8(0).u32(0).u8(65);
    for raw in [bad_tier.finish(), bad_pool.finish(), bad_count.finish()] {
        assert!(Greenhouse::decode(&mut Dec::new(&raw)).is_err());
    }

    // GhStock 往返不保存 warm_ml（解码后置 0）。
    let stock = GhStock {
        fertilizer: 7,
        water_micro: 320,
        warm_ml: 500,
    };
    let mut e = Enc::new();
    stock.encode(&mut e);
    let bytes = e.finish();
    let mut d = Dec::new(&bytes);
    let want_stock = GhStock {
        fertilizer: 7,
        water_micro: 320,
        warm_ml: 0,
    };
    assert_eq!(GhStock::decode(&mut d).unwrap(), want_stock);
    d.finish().unwrap();
}

#[test]
fn far_64bit_coords_keep_distinct_subjects_and_partition_invariance() {
    let shift: Coord = 1_i64 << 32;
    let (origin, far_pos, far_neg) = (
        pos_subject(0, 64, 0),
        pos_subject(shift, 64, 0),
        pos_subject(-shift, 64, 0),
    );
    let edge_max = pos_subject(Coord::MAX, 64, Coord::MIN);
    assert!(origin != far_pos && origin != far_neg && far_pos != far_neg && far_pos != edge_max);
    assert_eq!(edge_max, pos_subject(Coord::MAX, 64, Coord::MIN));

    let t = table();
    let pace = |stage: u8, at_ms: u64| {
        let ev = u64::from(stage) ^ at_ms;
        jitter_percent(99, edge_max, ev, PURPOSE_CROP_PACING, 80, 120)
    };
    let run = |steps: &[u64]| {
        let mut plot = Plot::plant(0, SEED, 0);
        let mut soil = Soil { nutrient: 25 };
        let mut ev = Vec::new();
        for &now in steps {
            let env = wet_env();
            ev.extend(plot.advance_field(now, &t, &mut soil, &env, true, |a| (true, a), pace));
        }
        (plot, soil, ev)
    };
    assert_eq!(
        run(&[300_000]),
        run(&[10_000, 45_000, 120_000, 200_000, 300_000])
    );
}
