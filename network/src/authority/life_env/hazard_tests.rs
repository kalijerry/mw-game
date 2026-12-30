//! 服务端细雪、轻皮甲免疫与冻伤读数的单元测试。

use super::super::state::AuthorityState;
use super::super::terrain::TerrainModule;
use super::hazard::{fire_contact_damage, has_light_boots, is_powder_snow_name};
use mw_mod_vitals::{ColdSensitivity, DamageSource, VitalsRec};
use mw_runtime::{ModuleSet, WorldConfig};
use mw_session::PlayerId;
use mw_world::{Chunk, ChunkPos, LocalPos, NameTable};
use std::sync::Arc;

#[test]
fn powder_snow_surroundings_and_fire_damage_helpers() {
    assert!(is_powder_snow_name(Some("base:powder_snow")));
    assert!(!is_powder_snow_name(Some("base:snow")));
    assert_eq!(fire_contact_damage(Some("base:fire")), 1);
    assert_eq!(fire_contact_damage(Some("base:soul_fire")), 2);

    let names = Arc::new(NameTable::from_names(
        ["air", "stone", "powder_snow"]
            .map(|n| format!("base:{n}"))
            .into(),
    ));
    let mut chunk = Chunk::default();
    for x in 0..16 {
        for z in 0..16 {
            chunk.set(LocalPos::new(x, 0, z), mw_world::BlockId(1));
        }
    }
    chunk.set(LocalPos::new(2, 1, 2), mw_world::BlockId(2));
    let mut set = ModuleSet::new();
    set.add(TerrainModule::new(
        (*names).clone(),
        [(ChunkPos::new(0, 0, 0), chunk)].into(),
    ));
    let world = set.build(WorldConfig::default()).unwrap();
    let mut st = AuthorityState::for_test(
        world,
        names.clone(),
        names,
        Default::default(),
        Default::default(),
    );
    let p = PlayerId(1);
    let feet = [2.5, 1.0, 2.5];
    st.admit_player(p, None, feet, 0);
    st.grants
        .grant(
            super::super::grants::hash_ticket(&[p.0 as u8; 32]),
            p,
            1,
            ChunkPos::new(0, 0, 0),
        )
        .unwrap();
    st.stand_for_test(p, feet);
    st.online.active_players.insert(p, 0);
    let env = st.surroundings(p);
    assert!(env.in_powder_snow, "{env:?}");
    assert!(!env.freeze_immune);
    assert_eq!(env.cold_sensitivity, ColdSensitivity::Normal);
    assert!(!has_light_boots(&st, p));

    // 冻伤进度查询与 DamageSource::Freeze 编码一致。
    let cfg = st.life.vitals.state.config().clone();
    let mut rec = VitalsRec::fresh(&cfg);
    rec.snap.freeze_ms = cfg.freeze_full_ms / 2;
    st.life.vitals.state.insert(p.0, rec, 0);
    assert_eq!(st.life.vitals.freeze_ms(p.0), cfg.freeze_full_ms / 2);
    assert_eq!(st.life.vitals.freeze_permille(p.0), 500);
    assert_eq!(DamageSource::Freeze.code(), 12);
}
