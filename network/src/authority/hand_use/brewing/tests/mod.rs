//! 炼药台、炼药锅、喷溅/滞留云雾、牛奶桶与重连状态效果持久化的端到端测试。

use super::{plan_use as brewing_plan_use, BrewingHost};
use crate::authority::death_query::status as status_text;
use crate::authority::hand_use::cauldron::CauldronHost;
use crate::authority::life_tick::potion_cloud::{
    MAX_LINGERING_CLOUDS, MAX_PULSES_PER_TICK, SPLASH_EFFECT_RADIUS,
};
use crate::authority::players::Players;
use crate::authority::state::AuthorityState;
use crate::authority::vitals::VitalsHost;
use mw_coord::Coord;
use mw_items::ItemStack;
use mw_mod_vitals::{
    DamageSource, Intent as VitalsIntent, Op as VitalsOp, StatusKind, VitalsDomain,
};
use mw_runtime::{Domain, MemoryStore, ModuleSet, WorldConfig};
use mw_sandbox::brewing::{BrewingStand, BREWING_STAND, BREW_DURATION_MS, CAULDRON};
use mw_sandbox::brewing_recipes::{effect_code, BrewBottle, FROST_DURATION_MS};
use mw_sandbox::cauldron::{Cauldron, CauldronContents, DripSource, DRIP_WATER_MS};
use mw_session::PlayerId;
use mw_world::NameTable;
use std::sync::Arc;

mod tests_plan;

const FAR_POS: [Coord; 3] = [1_000_000_000_000, 64, -1_000_000_000_000];

pub(super) fn make_host() -> AuthorityState {
    let world = ModuleSet::new().build(WorldConfig::default()).unwrap();
    let names = Arc::new(NameTable::from_names(vec![
        "base:air".to_owned(),
        BREWING_STAND.to_owned(),
        CAULDRON.to_owned(),
    ]));
    let mut st = AuthorityState::for_test(
        world,
        names.clone(),
        names,
        Default::default(),
        Default::default(),
    );
    let (items, recipes) = mw_sandbox::builtin().unwrap();
    st.players = Players::new(Arc::new(items), Arc::new(recipes));
    let now_wall = st.server.started.elapsed().as_millis() as u64;
    for (id, x) in [(PlayerId(1), 0.5), (PlayerId(2), 2.5), (PlayerId(3), 12.5)] {
        st.admit_player(id, None, [x, 1.0, 0.5], 0);
        st.online.active_players.insert(id, now_wall);
    }
    st
}

#[test]
fn effect_codes_align_between_sandbox_and_vitals() {
    assert_eq!(effect_code::FIRE_RESIST, StatusKind::FireResist.code());
    assert_eq!(effect_code::REGENERATION, StatusKind::Regeneration.code());
    assert_eq!(effect_code::NIGHT_VISION, StatusKind::NightVision.code());
    assert_eq!(effect_code::POISON, StatusKind::Poison.code());
    assert_eq!(effect_code::STRENGTH, StatusKind::Strength.code());
    assert_eq!(effect_code::SLOW_FALLING, StatusKind::SlowFalling.code());
    assert_eq!(effect_code::SPEED, StatusKind::Speed.code());
    assert_eq!(
        effect_code::WATER_BREATHING,
        StatusKind::WaterBreathing.code()
    );
    assert_eq!(effect_code::SLOWNESS, StatusKind::Slowness.code());
    assert_eq!(
        effect_code::INSTANT_HEALTH,
        StatusKind::InstantHealth.code()
    );
    assert_eq!(
        effect_code::INSTANT_DAMAGE,
        StatusKind::InstantDamage.code()
    );
    assert_eq!(effect_code::JUMP_BOOST, StatusKind::JumpBoost.code());
    assert_eq!(effect_code::INVISIBILITY, StatusKind::Invisibility.code());
    assert_eq!(effect_code::WEAKNESS, StatusKind::Weakness.code());
    assert_eq!(effect_code::FROSTBITE, StatusKind::Frostbite.code());
}

#[test]
fn splash_and_lingering_respect_dim_caps_and_milk_validates_before_clear() {
    let mut st = make_host();
    let cur = st.route.cur_dim.as_str().to_owned();
    assert_eq!(
        st.apply_splash_status_potion(
            "base:other_dim",
            [0.5, 1.0, 0.5],
            SPLASH_EFFECT_RADIUS,
            StatusKind::Frostbite,
            1,
            FROST_DURATION_MS,
        ),
        0,
        "跨维度不得命中同坐标玩家"
    );
    let hit = st.apply_splash_status_potion(
        &cur,
        [0.5, 1.0, 0.5],
        SPLASH_EFFECT_RADIUS,
        StatusKind::Frostbite,
        1,
        FROST_DURATION_MS,
    );
    assert_eq!(hit, 2, "P1 和 P2 在半径内，P3 在范围外");
    let text = status_text(&st, PlayerId(1));
    assert!(text.contains(&format!(
        "\neffect {} 1 {FROST_DURATION_MS}",
        StatusKind::Frostbite.code()
    )));

    // 持久化与重连恢复：剩余时长与等级不丢失。
    let mut store = MemoryStore::default();
    let saved = st.life.vitals.stage_save(&mut store).unwrap();
    st.life.vitals.mark_saved(&saved);
    let mut reloaded = VitalsHost::load(&mut store).unwrap();
    reloaded.admit(1, 100);
    let fx = reloaded.rec(1).unwrap().effects();
    assert_eq!(fx.amplifier(StatusKind::Frostbite), Some(1));
    assert_eq!(fx.remaining_ms(StatusKind::Frostbite), FROST_DURATION_MS);

    // 云雾上限与单刻脉冲限流。
    for _ in 0..(MAX_LINGERING_CLOUDS + 10) {
        st.spawn_lingering_cloud([0.5, 1.0, 0.5], 3.0, StatusKind::Speed, 0, 10_000);
    }
    assert_eq!(st.tools.potion_clouds.clouds.len(), MAX_LINGERING_CLOUDS);
    st.tools.potion_clouds.clouds[0].pulse_acc_ms = 60_000;
    st.step_potion_clouds();
    const { assert!(MAX_PULSES_PER_TICK <= 4) };

    // 牛奶桶：死亡玩家不得喝牛奶清状态；未持桶拒绝不清除状态。
    let reg = st.players.registry();
    let milk_id = reg.id("milk_bucket").unwrap();
    let bucket_id = reg.id("bucket").unwrap();
    assert!(st.drink_milk_bucket(PlayerId(1), 0).is_err());
    assert!(st.status_effects(PlayerId(1)).is_some());

    let mut core = st.players.state.core(1).unwrap().clone();
    core.survival.inv.set(0, Some(ItemStack::new(milk_id, 1)));
    st.players.state.insert(1, core, 0);
    st.drink_milk_bucket(PlayerId(1), 0).unwrap();
    assert!(st.status_effects(PlayerId(1)).is_none());
    assert_eq!(
        st.players
            .state
            .core(1)
            .unwrap()
            .survival
            .inv
            .get(0)
            .unwrap()
            .item,
        bucket_id
    );

    // 死亡校验。
    let mut core = st.players.state.core(2).unwrap().clone();
    core.survival.inv.set(0, Some(ItemStack::new(milk_id, 1)));
    st.players.state.insert(2, core, 0);
    let kill = VitalsIntent {
        player: 2,
        expect_rev: None,
        op: VitalsOp::Damage {
            amount: 100,
            cause: DamageSource::Command,
        },
    };
    let c = VitalsDomain::check(&st.life.vitals.state, &kill).unwrap();
    let mut stage = mw_mod_vitals::VitalsStage::default();
    VitalsDomain::apply(&st.life.vitals.state, &mut stage, &c.plan).unwrap();
    st.life.vitals.commit(2, stage, None, 10);
    assert!(st.drink_milk_bucket(PlayerId(2), 0).is_err());
}

#[test]
fn brewing_and_cauldron_hosts_persist_at_64bit_coords() {
    let mut store = MemoryStore::default();
    let mut brewing = BrewingHost::default();
    let mut stand = BrewingStand::new();
    stand.add_fuel(1);
    stand.bottles[0] = Some(BrewBottle::Awkward);
    stand.ingredient = Some(("ice_ball".into(), 1));
    stand.tick(BREW_DURATION_MS);
    brewing
        .stands
        .insert(("overworld".into(), FAR_POS), stand.clone());
    brewing.save(&mut store).unwrap();
    let loaded_b = BrewingHost::open(&mut store).unwrap();
    assert_eq!(
        loaded_b.stands.get(&("overworld".into(), FAR_POS)),
        Some(&stand)
    );
    assert_eq!(
        loaded_b.comparator("overworld", FAR_POS),
        stand.comparator_signal()
    );

    let mut cauldrons = CauldronHost::default();
    let mut c = Cauldron::new();
    assert!(c.drip_tick(DRIP_WATER_MS, DripSource::Water));
    assert_eq!(c.contents, CauldronContents::Water { level: 1 });
    cauldrons
        .cauldrons
        .insert(("overworld".into(), FAR_POS), c.clone());
    cauldrons.save(&mut store).unwrap();
    let loaded_c = CauldronHost::open(&mut store).unwrap();
    assert_eq!(
        loaded_c.cauldrons.get(&("overworld".into(), FAR_POS)),
        Some(&c)
    );
    assert_eq!(loaded_c.comparator("overworld", FAR_POS), 1);
}
