//! 炼药台、炼药锅、喷溅/滞留云雾、牛奶桶与重连状态效果持久化的端到端测试。

use super::BrewingHost;
use crate::authority::death_query::status as status_text;
use crate::authority::hand_use::cauldron::CauldronHost;
use crate::authority::life_tick::potion_cloud::SPLASH_EFFECT_RADIUS;
use crate::authority::players::Players;
use crate::authority::state::AuthorityState;
use crate::authority::vitals::VitalsHost;
use mw_coord::Coord;
use mw_items::ItemStack;
use mw_mod_vitals::StatusKind;
use mw_runtime::{MemoryStore, ModuleSet, WorldConfig};
use mw_sandbox::brewing::{BrewingStand, BREW_DURATION_MS};
use mw_sandbox::brewing_recipes::{effect_code, BrewBottle, PotionForm, FROST_DURATION_MS};
use mw_sandbox::cauldron::{Cauldron, CauldronContents, DripSource, DRIP_WATER_MS};
use mw_session::PlayerId;
use mw_world::NameTable;
use std::sync::Arc;

const FAR_POS: [Coord; 3] = [1_000_000_000_000, 64, -1_000_000_000_000];

fn make_host() -> AuthorityState {
    let world = ModuleSet::new().build(WorldConfig::default()).unwrap();
    let names = Arc::new(NameTable::from_names(vec!["base:air".to_owned()]));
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
fn splash_and_lingering_hit_nearby_players_and_persist_across_reconnect() {
    let mut st = make_host();
    let hit = st.apply_splash_status_potion(
        [0.5, 1.0, 0.5],
        SPLASH_EFFECT_RADIUS,
        StatusKind::Frostbite,
        1,
        FROST_DURATION_MS,
    );
    assert_eq!(hit, 2, "P1 和 P2 在半径内，P3 在范围外");
    assert_eq!(
        st.status_effects(PlayerId(1))
            .unwrap()
            .amplifier(StatusKind::Frostbite),
        Some(1)
    );
    assert_eq!(
        st.status_effects(PlayerId(2))
            .unwrap()
            .remaining_ms(StatusKind::Frostbite),
        FROST_DURATION_MS
    );
    assert!(st.status_effects(PlayerId(3)).is_none());

    // MWO1 状态文本携带 effect 行。
    let text = status_text(&st, PlayerId(1));
    assert!(
        text.contains(&format!(
            "\neffect {} 1 {FROST_DURATION_MS}",
            StatusKind::Frostbite.code()
        )),
        "missing effect line in {text}"
    );

    // 持久化与重连恢复：剩余时长与等级不丢失。
    let mut store = MemoryStore::default();
    let saved = st.life.vitals.stage_save(&mut store).unwrap();
    st.life.vitals.mark_saved(&saved);
    let mut reloaded = VitalsHost::load(&mut store).unwrap();
    reloaded.admit(1, 100);
    let fx = reloaded.rec(1).unwrap().effects();
    assert_eq!(fx.amplifier(StatusKind::Frostbite), Some(1));
    assert_eq!(fx.remaining_ms(StatusKind::Frostbite), FROST_DURATION_MS);

    // 滞留云雾同样作用于范围内玩家。
    st.spawn_lingering_cloud([0.5, 1.0, 0.5], 3.0, StatusKind::Speed, 0, 10_000);
    assert_eq!(st.tools.potion_clouds.clouds.len(), 1);
    assert_eq!(st.tools.potion_clouds.clouds[0].dim, "base:overworld");

    // 牛奶桶饮用清空全部效果并返还空桶。
    let reg = st.players.registry();
    let milk_id = reg.id("milk_bucket").unwrap();
    let bucket_id = reg.id("bucket").unwrap();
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

    let frost = BrewBottle::Potion {
        effect: effect_code::FROSTBITE,
        amplifier: 0,
        duration_ms: FROST_DURATION_MS,
        form: PotionForm::Drink,
        extended: false,
    };
    assert_eq!(BrewBottle::decode(&frost.encode()), Some(frost));
}
