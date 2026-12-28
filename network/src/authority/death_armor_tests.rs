//! 服务端权威护甲减伤与耐久损耗测试：减伤一致、同批损耗、无敌帧与穿透不磨损、致死与遗物共存。

use super::state::AuthorityState;
use super::terrain::TerrainModule;
use mw_items::{ItemRegistry, ItemStack};
use mw_mod_vitals::{DamageSource, VitalsRec};
use mw_runtime::{ModuleSet, WorldConfig};
use mw_session::PlayerId;
use mw_world::{Chunk, ChunkPos, LocalPos, NameTable};
use std::sync::Arc;

const P: PlayerId = PlayerId(1);
const SPOT: [f64; 3] = [3.5, 1.0, 3.5];

fn host() -> (AuthorityState, Arc<ItemRegistry>) {
    let names = Arc::new(NameTable::from_names(
        ["air", "stone", "lava", "water", "chest"]
            .map(|n| format!("base:{n}"))
            .into(),
    ));
    let mut chunk = Chunk::default();
    for x in 0..16 {
        for z in 0..16 {
            chunk.set(LocalPos::new(x, 0, z), mw_world::BlockId(1));
        }
    }
    let mut set = ModuleSet::new();
    set.add(TerrainModule::new(
        (*names).clone(),
        [(ChunkPos::new(0, 0, 0), chunk)].into(),
    ));
    let world = set.build(WorldConfig::default()).unwrap();
    let (items, recipes) = mw_sandbox::builtin().unwrap();
    let items = Arc::new(items);
    let recipes = Arc::new(recipes);
    let mut st = AuthorityState::for_test(
        world,
        names.clone(),
        names,
        Default::default(),
        Default::default(),
    );
    st.players = super::players::Players::new(items.clone(), recipes);
    st.admit_player(P, None, SPOT, 0);
    let cfg = st.life.vitals.state.config().clone();
    let rec = VitalsRec::fresh(&cfg);
    st.life.vitals.state.insert(P.0, rec, 0);
    st.online.active_players.insert(P, 0);
    (st, items)
}

fn equip_set(st: &mut AuthorityState, items: &ItemRegistry, prefix: &str) {
    let parts = ["helmet", "chestplate", "leggings", "boots"];
    let mut core = st.players.state.core(P.0).unwrap().clone();
    for (slot, part) in parts.iter().enumerate() {
        let key = format!("{prefix}_{part}");
        let id = items.id(&key).unwrap_or_else(|| panic!("missing {key}"));
        core.active_mut()
            .armor
            .set(slot, Some(ItemStack::new(id, 1)));
    }
    st.players.state.insert(P.0, core, 0);
}

#[test]
fn authority_armor_mitigates_damage_and_wears_in_same_step() {
    let (mut st, items) = host();
    equip_set(&mut st, &items, "heavy_iron");
    let stats = st
        .players
        .state
        .core(P.0)
        .unwrap()
        .active()
        .armor_stats(&items);
    let raw = 10u32;
    let expected_taken = stats.reduce_damage(raw);
    let expected_wear = mw_items::ArmorStats::durability_wear(raw);

    st.hurt(P, raw, DamageSource::Mob(7)).unwrap();
    assert_eq!(
        st.life.vitals.rec(P.0).unwrap().health(),
        20 - expected_taken
    );
    for slot in 0..4 {
        let stack = st
            .players
            .state
            .core(P.0)
            .unwrap()
            .active()
            .armor
            .get(slot)
            .unwrap();
        assert_eq!(items.armor_wear(stack), expected_wear);
    }

    // 同一刻无敌时间内再命中：不扣血也不额外磨损。
    st.hurt(P, raw, DamageSource::Mob(7)).unwrap();
    assert_eq!(
        st.life.vitals.rec(P.0).unwrap().health(),
        20 - expected_taken
    );
    for slot in 0..4 {
        let stack = st
            .players
            .state
            .core(P.0)
            .unwrap()
            .active()
            .armor
            .get(slot)
            .unwrap();
        assert_eq!(items.armor_wear(stack), expected_wear);
    }
}

#[test]
fn authority_feather_drop_not_double_reduced_and_magma_and_ward_shell_work() {
    use mw_items::enchant::{EnchantData, EnchantEntry};
    let (mut st, items) = host();
    let ench = |entries: &[(&str, u8)]| {
        let mut d = EnchantData {
            version: 1,
            imprints_used: 0,
            entries: entries
                .iter()
                .map(|(id, lv)| EnchantEntry::new(*id, *lv))
                .collect(),
            trailing: Vec::new(),
        };
        d.sort_entries();
        d
    };
    let boots_id = items.id("iron_boots").unwrap();
    let boots = items
        .with_enchant(
            ItemStack::new(boots_id, 1),
            Some(&ench(&[
                ("feather_drop", 3),
                ("frost_stride", 1),
                ("magma_walk", 1),
                ("ward_shell", 3),
            ])),
        )
        .unwrap();
    let mut core = st.players.state.core(P.0).unwrap().clone();
    core.survival.armor.set(3, Some(boots));
    st.players.state.insert(P.0, core, 1);

    // 坠落伤害不在 mitigate_damage 中再次乘以 feather_drop 750‰，由 note_fall 单次结算。
    let (fall_taken, fall_wear) =
        super::death_armor::mitigate_damage(&st, P, 8, DamageSource::Fall);
    assert_eq!(fall_taken, 8);
    assert!(fall_wear.is_none());

    // FrostMagma 共鸣使 Lava 伤害在 mitigate_damage 中归零（免疫）；且 bypass 仍不扣耐久。
    let (lava_taken, lava_wear) =
        super::death_armor::mitigate_damage(&st, P, 6, DamageSource::Lava);
    assert_eq!(lava_taken, 0);
    assert!(lava_wear.is_none());

    // ward_shell 3 级增加 +3 防御。
    let base_def = items.get(boots_id).armor.unwrap().defense;
    let stats = st
        .players
        .state
        .core(P.0)
        .unwrap()
        .active()
        .armor_stats_enchanted(&items, [false; 4]);
    assert_eq!(stats.defense, base_def + 3);
}

#[test]
fn authority_bypass_sources_skip_armor_and_wear() {
    let (mut st, items) = host();
    equip_set(&mut st, &items, "heavy_iron");

    st.hurt(P, 5, DamageSource::Fall).unwrap();
    assert_eq!(st.life.vitals.rec(P.0).unwrap().health(), 15);
    for slot in 0..4 {
        let stack = st
            .players
            .state
            .core(P.0)
            .unwrap()
            .active()
            .armor
            .get(slot)
            .unwrap();
        assert_eq!(items.armor_wear(stack), 0);
    }

    st.world.advance(1000).unwrap();
    st.hurt(P, 4, DamageSource::Command).unwrap();
    assert_eq!(st.life.vitals.rec(P.0).unwrap().health(), 11);
    for slot in 0..4 {
        let stack = st
            .players
            .state
            .core(P.0)
            .unwrap()
            .active()
            .armor
            .get(slot)
            .unwrap();
        assert_eq!(items.armor_wear(stack), 0);
    }
}

#[test]
fn authority_armor_breaks_on_lethal_or_final_hit_and_keeps_relic_flow() {
    let (mut st, items) = host();
    let helm = items.id("fiber_helmet").unwrap();
    let max_dur = items.get(helm).armor.unwrap().max_durability;
    let sand = items.id("sand").unwrap();
    let mut core = st.players.state.core(P.0).unwrap().clone();
    let worn = items
        .damage_armor(ItemStack::new(helm, 1), max_dur - 1)
        .unwrap();
    core.active_mut().armor.set(0, Some(worn));
    core.active_mut().inv.set(0, Some(ItemStack::new(sand, 8)));
    st.players.state.insert(P.0, core, 0);

    // 致死一击：头盔在同一步磨损碎裂，且遗物流程正常办完。
    st.hurt(P, 30, DamageSource::Mob(3)).unwrap();
    let rec = st.life.vitals.rec(P.0).unwrap();
    assert!(rec.is_dead() && rec.relic_done);
    assert!(
        st.players
            .state
            .core(P.0)
            .unwrap()
            .active()
            .armor
            .get(0)
            .is_none(),
        "致死一击同样应结算护甲磨损碎裂"
    );
}

#[test]
fn a_worn_shield_charm_soaks_hits_on_the_server() {
    use super::life_tick_tests::{health, host as plain_host, P};
    let reg = ItemRegistry::from_json(
        r#"{"items":[{"key":"charm_shield","name":"谐盾护符","category":"other"}]}"#,
    )
    .unwrap();
    let charm = reg.id("charm_shield").unwrap();
    let recipes = mw_items::RecipeRegistry::from_json(&reg, r#"{"recipes":[]}"#).unwrap();
    let mut st = plain_host(mw_mod_diet::Intensity::Standard, 20);
    let mut core = st.players.state.core(P.0).unwrap().clone();
    st.players = super::players::Players::new(Arc::new(reg), Arc::new(recipes));
    core.active_mut()
        .trinkets
        .set(5, Some(ItemStack::new(charm, 1)));
    st.players.state.insert(P.0, core, 0);
    // 护盾 20 点：第一下 15 全挡，第二下 8 只穿过 3。
    st.hurt(P, 15, DamageSource::Turret).unwrap();
    assert_eq!(health(&st), 20);
    st.hurt(P, 8, DamageSource::Turret).unwrap();
    assert_eq!(health(&st), 17);
}

#[test]
fn a_death_is_announced_to_everyone_else() {
    let (mut st, _items) = host();
    let other = PlayerId(2);
    st.admit_player(other, None, SPOT, 0);
    let rec = VitalsRec::fresh(&st.life.vitals.state.config().clone());
    st.life.vitals.state.insert(other.0, rec, 0);
    st.online.active_players.insert(other, 0);
    st.grants.set_display_name(P, "阿一").unwrap();

    st.hurt(P, 30, DamageSource::Fall).unwrap();

    let texts = |st: &AuthorityState, who| {
        let batch = st.online.chat.poll_since(who, 0, 16);
        let texts = batch.messages.into_iter().map(|m| m.text);
        texts.collect::<Vec<_>>()
    };
    assert_eq!(texts(&st, other), ["阿一 摔死了"]);
    assert!(texts(&st, P).is_empty(), "死者自己那行由客户端写");
}
