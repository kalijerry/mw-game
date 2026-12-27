//! 菜单里的“试玩大地图”：除画面与光影外的场景都在里面。

use crate::{hosted::Hosted, map, Scene, Trial};

pub(super) const TRIALS: &[Trial] = &[Trial {
    id: map::MAP_ID,
    creative: true,
    flying: false,
    top_tier: false,
    items: &[],
    look: (0., -0.35),
    scene: Scene::Hosted(Hosted::standing(map::build, 0, 0)),
}];
