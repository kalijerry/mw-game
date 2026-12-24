//! “巨型建筑”类的试玩场景。

use crate::{hosted::Hosted, scenes, simple, Scene, Trial};

pub(super) const TRIALS: &[Trial] = &[
    Trial {
        id: "forge",
        creative: true,
        flying: true,
        top_tier: false,
        items: &[],
        look: (0., 0.),
        scene: Scene::Hosted(Hosted {
            build: simple::forge,
            // 飞在控制器跟前。
            feet: [0.5, 176., -46.5],
            sweep: false,
        }),
    },
    Trial {
        id: "gyro",
        creative: true,
        flying: false,
        top_tier: false,
        items: &[],
        look: (0., 0.1),
        scene: Scene::Hosted(Hosted::standing(simple::gyro, 0, 0)),
    },
    Trial {
        id: "sky_towers",
        creative: true,
        flying: false,
        top_tier: false,
        items: &[("lift_pad", 16), ("torch", 64), ("concrete", 64)],
        look: (0., 0.55),
        scene: Scene::Hosted(Hosted::standing(
            scenes::sky_towers,
            scenes::SKY_TOWERS_STAND[0],
            scenes::SKY_TOWERS_STAND[1],
        )),
    },
];
