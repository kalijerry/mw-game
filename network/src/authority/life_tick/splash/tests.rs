//! 喷洒药剂：范围内的队友一起受益，范围外的不受影响。

use crate::authority::diet::DietHost;
use crate::authority::{pack_wire, players::Players, state::AuthorityState};
use mw_mod_diet::{DietRules, Intensity};
use mw_runtime::{ModuleSet, PackPlan, WorldConfig};
use mw_session::PlayerId;
use mw_world::{ChunkPos, NameTable};
use std::sync::Arc;

const ME: PlayerId = PlayerId(1);
const NEAR: PlayerId = PlayerId(2);
const FAR: PlayerId = PlayerId(3);

fn state() -> AuthorityState {
    let plan = PackPlan {
        ordered: mw_packs::builtin().manifests().into_iter().collect(),
    };
    let world = ModuleSet::new().build(WorldConfig::default()).unwrap();
    let names = Arc::new(NameTable::from_names(vec!["base:air".to_owned()]));
    let mut st = AuthorityState::for_test(
        world,
        names.clone(),
        names,
        Default::default(),
        Default::default(),
    );
    let (items, recipes) = pack_wire::build(&plan).unwrap();
    st.life.diets = DietHost::new(&items, Intensity::Standard, Default::default());
    st.players = Players::new(Arc::new(items), Arc::new(recipes));
    let spots = [(ME, 0.5), (NEAR, 6.5), (FAR, 20.5)];
    for (who, x) in spots {
        st.grants
            .grant([who.0 as u8; 32], who, 1, ChunkPos::new(0, 0, 0))
            .unwrap();
        st.admit_player(who, None, [x, 1.0, 0.5], 0);
        st.online.active_players.insert(who, 0);
    }
    st
}

fn speed(st: &AuthorityState, who: PlayerId) -> i32 {
    let diet = st.life.diets.get(who.0).unwrap();
    let rules = DietRules {
        nutrients: true,
        variety: true,
    };
    diet.nutrition(&rules).buffs.move_speed
}

#[test]
fn a_splash_potion_reaches_teammates_nearby() {
    let mut st = state();
    st.splash_share(ME, "potion_light_splash", 0).unwrap();
    assert_eq!(speed(&st, NEAR), 20);
    assert_eq!(speed(&st, FAR), 0);
    // 喝的人自己那份走进食命令，这里不重复给。
    assert_eq!(speed(&st, ME), 0);
}
