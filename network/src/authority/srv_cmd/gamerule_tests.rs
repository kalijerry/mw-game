//! `/gamerule` 注册表、持久化兼容、权限校验、全体播报与核心查询点定向测试。

use super::super::grants::CommandPerm;
use super::super::srv_cmd_parse::ServerWorldState;
use super::super::state::AuthorityState;
use super::{gamerule, ServerCommand};
use mw_cheats::{Gamerules, RuleValue, GAMERULES_DOMAIN};
use mw_mod_vitals::DamageSource;
use mw_runtime::{ModuleSet, WorldConfig};
use mw_save::{SaveError, StateStore};
use mw_session::PlayerId;
use mw_world::NameTable;
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

#[derive(Default)]
struct MemStore(BTreeMap<String, Vec<u8>>);

impl StateStore for MemStore {
    fn read_state(&mut self, domain: &str) -> Result<Option<Vec<u8>>, SaveError> {
        Ok(self.0.get(domain).cloned())
    }
    fn write_state(&mut self, domain: &str, bytes: &[u8]) -> Result<(), SaveError> {
        self.0.insert(domain.to_owned(), bytes.to_vec());
        Ok(())
    }
    fn remove_state(&mut self, domain: &str) -> Result<(), SaveError> {
        self.0.remove(domain);
        Ok(())
    }
}

fn test_state() -> AuthorityState {
    let world = ModuleSet::new().build(WorldConfig::default()).unwrap();
    let empty = Arc::new(NameTable::from_names(Vec::new()));
    AuthorityState::for_test(
        world,
        empty.clone(),
        empty,
        Arc::new(RwLock::new(BTreeMap::new())),
        BTreeMap::new(),
    )
}

#[test]
fn parses_gamerule_validates_bounds_and_splits_perms() {
    let query = ServerCommand::parse("/gamerule keepInventory").unwrap();
    assert_eq!(
        query,
        ServerCommand::Gamerule {
            rule: "keepInventory",
            value: None,
        }
    );
    assert_eq!(query.required_perm(), CommandPerm::Player);

    let set = ServerCommand::parse("/gamerule playerssleepingpercentage 25").unwrap();
    assert_eq!(
        set,
        ServerCommand::Gamerule {
            rule: "playersSleepingPercentage",
            value: Some(RuleValue::Int(25)),
        }
    );
    assert_eq!(set.required_perm(), CommandPerm::Creative);

    assert!(ServerCommand::parse("/gamerule").is_err());
    assert!(ServerCommand::parse("/gamerule unknownRule").is_err());
    assert!(ServerCommand::parse("/gamerule unknownRule true").is_err());
    assert!(ServerCommand::parse("/gamerule playersSleepingPercentage 101").is_err());
    assert!(ServerCommand::parse("/gamerule randomTickSpeed 5000").is_err());
    assert!(ServerCommand::parse("/gamerule keepInventory maybe").is_err());
}

#[test]
fn load_rules_handles_old_saves_legacy_migration_and_corruption() {
    let mut empty = MemStore::default();
    let fresh = ServerWorldState::default().load_rules(&mut empty).unwrap();
    assert_eq!(fresh.gamerules, Gamerules::default());

    let mut legacy = MemStore::default();
    legacy
        .write_state("authority-keep-inventory", &[1])
        .unwrap();
    let migrated = ServerWorldState::default().load_rules(&mut legacy).unwrap();
    assert!(migrated.keeps_inventory());
    assert!(migrated.gamerules.do_daylight_cycle);

    let mut corrupt = MemStore::default();
    corrupt.write_state(GAMERULES_DOMAIN, b"garbage").unwrap();
    assert!(ServerWorldState::default()
        .load_rules(&mut corrupt)
        .is_err());

    let mut bad_legacy = MemStore::default();
    bad_legacy
        .write_state("authority-keep-inventory", &[9])
        .unwrap();
    assert!(ServerWorldState::default()
        .load_rules(&mut bad_legacy)
        .is_err());

    let mut round = MemStore::default();
    let mut saved = ServerWorldState::default();
    saved.gamerules.tnt_explodes = false;
    saved.gamerules.spawn_radius = 64;
    saved.save_rules(&mut round).unwrap();
    let loaded = ServerWorldState::default().load_rules(&mut round).unwrap();
    assert!(!loaded.gamerules.tnt_explodes);
    assert_eq!(loaded.gamerules.spawn_radius, 64);

    let meta_text = saved.gamerules.encode_text();
    let from_meta = ServerWorldState::default()
        .load_rules_with_meta(&mut empty, Some(&meta_text))
        .unwrap();
    assert!(!from_meta.gamerules.tnt_explodes);
    assert_eq!(from_meta.gamerules.spawn_radius, 64);
}

#[test]
fn daylight_and_weather_freeze_never_pause_sim_ms() {
    let mut st = test_state();
    let p = PlayerId(7);
    let sim0 = st.wildlife.environment().sim_ms();
    let phase0 = st.wildlife.environment().phase_ms();
    let weather0 = st.wildlife.environment().weather().to_owned();

    gamerule::run(&mut st, p, "doDaylightCycle", Some(RuleValue::Bool(false))).unwrap();
    gamerule::run(&mut st, p, "doWeatherCycle", Some(RuleValue::Bool(false))).unwrap();

    // 推进 30 分钟（远超天气保持期）：sim_ms 严格前进，视觉相位与天气保持不变。
    st.wildlife.tick(1_800_000).unwrap();
    assert_eq!(st.wildlife.environment().sim_ms(), sim0 + 1_800_000);
    assert_eq!(st.wildlife.environment().phase_ms(), phase0);
    assert_eq!(st.wildlife.environment().weather(), weather0);

    // 全体在线玩家收到变更广播通知。
    let batch = st.online.chat.poll_since(PlayerId(99), 0, 10);
    let texts: Vec<_> = batch.messages.iter().map(|m| m.text.as_str()).collect();
    assert!(texts
        .iter()
        .any(|t| t.contains("doDaylightCycle set to false")));
    assert!(texts
        .iter()
        .any(|t| t.contains("doWeatherCycle set to false")));
}

#[test]
fn query_points_honor_damage_regen_and_sleep_rules() {
    let mut st = test_state();
    assert!(!gamerule::damage_blocked(&st, DamageSource::Fall));
    assert!(!gamerule::damage_blocked(&st, DamageSource::Fire));
    assert!(!gamerule::damage_blocked(&st, DamageSource::Drowning));

    st.server.srv_world.gamerules.fall_damage = false;
    st.server.srv_world.gamerules.fire_damage = false;
    st.server.srv_world.gamerules.drowning_damage = false;
    st.server.srv_world.gamerules.natural_regeneration = false;
    st.server.srv_world.gamerules.players_sleeping_percentage = 50;

    assert!(gamerule::damage_blocked(&st, DamageSource::Fall));
    assert!(gamerule::damage_blocked(&st, DamageSource::Fire));
    assert!(gamerule::damage_blocked(&st, DamageSource::Lava));
    assert!(gamerule::damage_blocked(&st, DamageSource::Drowning));

    let mut env = mw_mod_vitals::Surroundings {
        regen: true,
        head_in_water: true,
        fire_resist: 0,
        ..Default::default()
    };
    gamerule::apply_env_rules(&st, &mut env);
    assert!(!env.regen);
    assert!(!env.head_in_water);
    assert_eq!(env.fire_resist, 100);
    assert_eq!(st.server.srv_world.gamerules.required_sleepers(3), 2);
    st.server.srv_world.gamerules.players_sleeping_percentage = 0;
    assert_eq!(st.server.srv_world.gamerules.required_sleepers(5), 1);
}

#[test]
fn non_admin_player_cannot_modify_gamerule_via_execute_server_command() {
    use super::super::exec_srv::execute_server_command;
    use mw_session::OpId;

    let mut st = test_state();
    let ticket = [55u8; 32];
    st.grants
        .grant(
            super::super::hash_ticket(&ticket),
            PlayerId(12),
            1,
            mw_world::ChunkPos::new(0, 0, 0),
        )
        .unwrap();

    let q = ServerCommand::parse("/gamerule keepInventory").unwrap();
    let ok =
        execute_server_command(&mut st, &ticket, OpId(1), "/gamerule keepInventory", &q).unwrap();
    assert_eq!(ok.message, "gamerule keepInventory = false");

    let s = ServerCommand::parse("/gamerule keepInventory true").unwrap();
    assert!(execute_server_command(
        &mut st,
        &ticket,
        OpId(2),
        "/gamerule keepInventory true",
        &s
    )
    .is_err());
    assert!(!st.server.srv_world.keeps_inventory());
}

#[test]
fn random_tick_speed_syncs_clamps_broadcasts_and_persists() {
    let mut st = test_state();
    let p = PlayerId(7);

    gamerule::run(&mut st, p, "randomTickSpeed", Some(RuleValue::Int(0))).unwrap();
    assert_eq!(st.server.srv_world.gamerules.random_tick_speed, 0);
    assert_eq!(st.dim.wildlife.random_tick_speed(), 0);

    // 超出物理上限的值保留在规则表中，同时物理域夹紧到 MAX_RANDOM_TICK_SPEED。
    gamerule::run(&mut st, p, "randomTickSpeed", Some(RuleValue::Int(500))).unwrap();
    assert_eq!(st.server.srv_world.gamerules.random_tick_speed, 500);
    assert_eq!(
        st.dim.wildlife.random_tick_speed(),
        mw_mod_voxel_sim::MAX_RANDOM_TICK_SPEED
    );

    gamerule::run(&mut st, p, "randomTickSpeed", Some(RuleValue::Int(12))).unwrap();
    assert_eq!(st.dim.wildlife.random_tick_speed(), 12);

    // 全体在线玩家收到系统播报。
    let batch = st.online.chat.poll_since(PlayerId(99), 0, 10);
    assert!(batch
        .messages
        .iter()
        .any(|m| m.text.contains("randomTickSpeed set to 12")));

    // 保存并重开后，经 apply_gamerules 还原随机刻速率。
    let mut store = MemStore::default();
    st.server.srv_world.save_rules(&mut store).unwrap();
    let mut restarted = test_state();
    restarted.server.srv_world = ServerWorldState::default().load_rules(&mut store).unwrap();
    let rules = restarted.server.srv_world.gamerules;
    restarted.wildlife.apply_gamerules(&rules).unwrap();
    restarted.set_random_tick_speed(rules.random_tick_speed);
    assert_eq!(restarted.dim.wildlife.random_tick_speed(), 12);
}
