//! 多首领并发交战、光环叠加与统一账本联调集成测试。
//! 覆盖：凋蚀首领、深暗盲守与村落劫掠同时活跃推进、信标/潮涌光环叠加与失活退化、
//! 逐一击败/结算时的账本实时同步、`prune_inactive` 非空清理计数及步频无关确定性。

use mw_combat::{
    beacon_conduit::*, boss_event_ledger::*, deep_warden::*, village_raid::*, wither_boss::*,
};
use mw_coord::Coord;
use serde::de::{DeserializeSeed, Deserializer, MapAccess, SeqAccess, Visitor};
use serde::Deserialize;
use serde_json::Error as DeError;

type BarPair = (BossBarId, BossBarView);

fn make_wither(base_pos: [Coord; 3], charge: u32) -> WitherBossState {
    use SummonMaterial as Sm;
    let (s, k, e) = (Sm::SoulSoil, Sm::ScorchedSkull, Sm::Empty);
    let p = WitherSummonPattern {
        base_pos,
        orientation: SummonOrientation::AlongX,
        stem_bottom: s,
        stem_top: s,
        arm_left: s,
        arm_right: s,
        skull_left: k,
        skull_center: k,
        skull_right: k,
        wing_air_left: e,
        wing_air_right: e,
    };
    WitherBossState::try_summon(p)
        .unwrap()
        .with_charge_ticks(charge)
}

fn awaken_warden(pos: [Coord; 3], source_id: u64) -> DeepWardenState {
    let mut w = DeepWardenState::new(pos);
    let kind = DeepWardenVibrationKind::ShriekTrigger;
    let s = VibrationEvent {
        source_id,
        pos: [pos[0] + 2, pos[1], pos[2]],
        kind,
        occluded: false,
    };
    for _ in 0..3 {
        assert!(w.record_shriek(s).is_empty());
    }
    assert_eq!(w.record_shriek(s), vec![DeepWardenEvent::StartedEmerging]);
    w
}

fn make_raid(center: [Coord; 3], level: u8, prep: u32) -> VillageRaidState {
    let area = RaidTriggerArea {
        center,
        radius: 64,
        active_village: true,
    };
    VillageRaidState::try_start(level, center, area)
        .unwrap()
        .with_timings(prep, 10_000)
}

fn sync_all(
    l: &mut BossEventLedger,
    w: &WitherBossState,
    d: &DeepWardenState,
    r: &VillageRaidState,
) {
    l.sync_wither(11, w);
    l.sync_deep_warden(22, d);
    l.sync_village_raid(33, r);
}

fn beacon(
    pos: [Coord; 3],
    sky: bool,
    primary: BeaconPower,
    sec: Option<BeaconPower>,
) -> BeaconState {
    let sel = Some(BeaconSelection {
        primary,
        secondary: sec,
    });
    BeaconState::evaluate(pos, [true; 4], sky, &[RgbColor::new(0, 200, 255)], sel)
}

fn ledger_from_pairs(pairs: Vec<BarPair>) -> BossEventLedger {
    struct SeqDe(Option<Vec<BarPair>>);
    struct MapDe(std::vec::IntoIter<BarPair>, Option<BossBarView>);
    macro_rules! impl_de {
        ($t:ident, $m:ident) => {
            impl<'de> Deserializer<'de> for $t {
                type Error = DeError;
                fn deserialize_any<V: Visitor<'de>>(self, v: V) -> Result<V::Value, DeError> {
                    v.$m(self)
                }
                serde::forward_to_deserialize_any! {
                    bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string bytes
                    byte_buf option unit unit_struct newtype_struct seq tuple tuple_struct map
                    struct enum identifier ignored_any
                }
            }
        };
    }
    impl_de!(SeqDe, visit_seq);
    impl_de!(MapDe, visit_map);
    impl<'de> SeqAccess<'de> for SeqDe {
        type Error = DeError;
        fn next_element_seed<T: DeserializeSeed<'de>>(
            &mut self,
            s: T,
        ) -> Result<Option<T::Value>, DeError> {
            self.0
                .take()
                .map(|p| s.deserialize(MapDe(p.into_iter(), None)))
                .transpose()
        }
    }
    impl<'de> MapAccess<'de> for MapDe {
        type Error = DeError;
        fn next_key_seed<K: DeserializeSeed<'de>>(
            &mut self,
            s: K,
        ) -> Result<Option<K::Value>, DeError> {
            let Some((id, view)) = self.0.next() else {
                return Ok(None);
            };
            self.1 = Some(view);
            s.deserialize(serde_json::to_value(id).unwrap()).map(Some)
        }
        fn next_value_seed<V: DeserializeSeed<'de>>(&mut self, s: V) -> Result<V::Value, DeError> {
            s.deserialize(serde_json::to_value(self.1.take().unwrap()).unwrap())
        }
    }
    BossEventLedger::deserialize(SeqDe(Some(pairs))).unwrap()
}

#[test]
fn concurrent_bosses_aura_stacking_and_sequential_resolution() {
    use {AuraEffectKind as Ae, BeaconPower as Bp, DeepWardenEvent as De, WitherStepEvent as We};
    let o: [Coord; 3] = [2_000_000_000_000, 64, -1_500_000_000_000];
    let p: [Coord; 3] = [o[0] + 8, o[1], o[2] + 4];
    let mut wither = make_wither(o, 10);
    let mut warden = awaken_warden([o[0] + 4, o[1], o[2]], 7);
    let mut raid = make_raid(o, 1, 10);
    let mut ledger = BossEventLedger::new();
    let (p2, c_pos) = ([o[0] + 6, o[1], o[2]], [o[0] + 10, o[1], o[2] + 6]);
    let b1 = beacon(o, true, Bp::Haste, Some(Bp::Haste));
    let b2 = beacon(p2, true, Bp::Strength, Some(Bp::Regeneration));
    let b_far = beacon([o[0] + 500, o[1], o[2]], true, Bp::Speed, None);
    let c = ConduitAuraSource {
        pos: c_pos,
        status: evaluate_conduit(true, 42),
    };
    let wev = wither.advance_ticks(10, true);
    assert!(matches!(wev[..], [We::SpawnExplosionTriggered { .. }]));
    let dev = warden.advance_ticks(u64::from(DEEP_WARDEN_EMERGE_TICKS));
    assert!(dev.contains(&De::FinishedEmerging));
    assert!(matches!(
        raid.advance_ticks(10, true),
        RaidStepEvent::WaveStarted { wave: 1, .. }
    ));
    sync_all(&mut ledger, &wither, &warden, &raid);
    assert_eq!(ledger.active_count(), 3);
    assert!(warden.is_in_darkness_aura(p));
    let far_x = o[0] + 4 + Coord::from(DEEP_WARDEN_DARKNESS_RADIUS) + 1;
    assert!(!warden.is_in_darkness_aura([far_x, o[1], o[2]]));
    let aura = summarize_aura_buffs(p, &[b1, b2, b_far], &[c]);
    assert_eq!(
        (aura.active_beacon_sources, aura.active_conduit_sources),
        (2, 1)
    );
    let has = |k| aura.effects.iter().any(|e| e.effect == k);
    let h = aura.effects.iter().find(|e| e.effect == Ae::Haste).unwrap();
    assert_eq!((h.level, h.source_count), (2, 2));
    assert!(has(Ae::Strength) && has(Ae::Regeneration));
    assert!(has(Ae::WaterBreathing) && has(Ae::NightVision) && !has(Ae::Speed));
    let b_blk = beacon(
        [o[0] + 6, o[1], o[2]],
        false,
        Bp::Strength,
        Some(Bp::Regeneration),
    );
    let dry = ConduitAuraSource {
        pos: c_pos,
        status: evaluate_conduit(false, 42),
    };
    let deg = summarize_aura_buffs(p, &[b1, b_blk], &[dry]);
    assert_eq!(deg, summarize_aura_buffs(p, &[b_blk, b1], &[dry]));
    assert_eq!(
        (deg.active_beacon_sources, deg.active_conduit_sources),
        (1, 0)
    );
    assert!(deg.effects.len() == 1 && deg.effects[0].effect == Ae::Haste);
    let half = WITHER_MAX_HEALTH - WITHER_ARMORED_THRESHOLD;
    assert_eq!(
        wither.apply_damage(half, WitherDamageKind::Melee),
        We::EnteredArmoredCharge
    );
    assert_eq!(wither.apply_damage(40, WitherDamageKind::Arrow), We::None);
    let (ev_chase, ev_sonic) = (
        warden.apply_damage(100, Some((7, p))),
        warden.try_start_sonic_charge(p),
    );
    assert_eq!(ev_chase, vec![De::EnteredChasing { target_id: 7 }]);
    assert_eq!(ev_sonic, Some(De::StartedSonicCharge { target_id: 7 }));
    let sev = warden.advance_ticks(u64::from(DEEP_WARDEN_SONIC_CHARGE_TICKS));
    assert!(matches!(sev.as_slice(), [De::SonicBlastFired(hit)] if hit.ignores_walls));
    raid.record_kills(1, true);
    sync_all(&mut ledger, &wither, &warden, &raid);
    let s = ledger.snapshot();
    assert_eq!((s[0].color, s[0].progress_bps), (BossBarColor::Red, 5_000));
    assert_eq!((s[1].color, s[1].progress_bps), (BossBarColor::Blue, 8_000));
    assert!(
        s[2].style == BossBarStyle::Segments10
            && s[2].progress_bps > 0
            && s[2].progress_bps < 10_000
    );
    let drop = We::Defeated {
        star_core_drops: WITHER_STAR_CORE_DROP_COUNT,
    };
    let wk = wither.apply_damage(WITHER_ARMORED_THRESHOLD, WitherDamageKind::Melee);
    assert!(wk == drop && ledger.sync_wither(11, &wither).is_none() && ledger.active_count() == 2);
    let dk = warden.apply_damage(warden.health, Some((7, p)));
    assert!(dk == vec![De::Defeated] && ledger.sync_deep_warden(22, &warden).is_none());
    assert_eq!(ledger.active_count(), 1);
    let mut reward = None;
    for _ in 0..raid.total_waves {
        if let RaidPhase::Preparing {
            prepare_remaining_ticks: t,
        } = raid.phase
        {
            raid.advance_ticks(u64::from(t), true);
        }
        if let RaidPhase::Active {
            enemies_remaining: e,
            ..
        } = raid.phase
        {
            if let RaidStepEvent::Victory(r) = raid.record_kills(e, true) {
                reward = Some(r);
            }
        }
    }
    let rw = reward.expect("raid victory");
    assert_eq!((rw.level, rw.discount_bps), (1, 3_000));
    assert!(ledger.sync_village_raid(33, &raid).is_none() && ledger.snapshot().is_empty());
}

#[test]
fn ledger_prune_inactive_removes_stale_entries_and_keeps_active() {
    let o: [Coord; 3] = [-100, 64, 250];
    let mut w = make_wither(o, 1);
    w.advance_ticks(1, false);
    let mut d = awaken_warden(o, 3);
    d.phase = DeepWardenPhase::Chasing { target_id: 3 };
    let r = make_raid(o, 2, 5);
    let (aw, ar) = (project_wither_bar(1, &w), project_village_raid_bar(3, &r));
    let (mut sw, mut sd) = (project_wither_bar(91, &w), project_deep_warden_bar(92, &d));
    (sw.active, sd.active) = (false, false);
    let mut loaded = ledger_from_pairs(vec![(aw.id, aw), (ar.id, ar), (sw.id, sw), (sd.id, sd)]);
    assert_eq!((loaded.active_count(), loaded.prune_inactive()), (2, 2));
    assert_eq!((loaded.active_count(), loaded.prune_inactive()), (2, 0));
    assert!(loaded
        .remove(BossBarId::new(BossEventKind::WitherBoss, 1))
        .is_some());
    assert_eq!(loaded.active_count(), 1);
    loaded.clear();
    assert_eq!(loaded.active_count(), 0);
}

fn run_stepped(
    step: u64,
) -> (
    WitherBossState,
    DeepWardenState,
    VillageRaidState,
    BossEventLedger,
) {
    let o: [Coord; 3] = [0, 64, 0];
    let (mut w, mut d, mut r) = (make_wither(o, 20), awaken_warden(o, 5), make_raid(o, 2, 20));
    let mut ledger = BossEventLedger::new();
    for _ in 0..(120 / step) {
        w.advance_ticks(step, true);
        d.advance_ticks(step);
        r.advance_ticks(step, true);
        sync_all(&mut ledger, &w, &d, &r);
    }
    (w, d, r, ledger)
}

#[test]
fn multi_boss_step_frequency_determinism() {
    let (w1, d1, r1, l1) = run_stepped(1);
    let (w5, d5, r5, l5) = run_stepped(5);
    assert_eq!((&w1, &d1, &r1, &l1), (&w5, &d5, &r5, &l5));
    assert_eq!(w1.phase, WitherPhase::Airborne);
    assert!(matches!(d1.phase, DeepWardenPhase::Emerging { .. }));
    assert!(matches!(r1.phase, RaidPhase::Active { .. }));
}
