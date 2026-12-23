//! “魔法”类的试玩场景。

use crate::{infusion, life, rites, Scene, Trial};

pub(super) const TRIALS: &[Trial] = &[
    Trial {
        id: "ritual",
        creative: false,
        flying: false,
        top_tier: false,
        items: &[("herb_bundle", 16), ("ritual_circle_mark", 16)],
        look: (0., -0.4),
        scene: Scene::Flat(rites::build),
    },
    Trial {
        id: "infusion",
        creative: false,
        flying: false,
        top_tier: false,
        items: &[
            ("quartz", 8),
            ("glass", 16),
            ("log", 16),
            ("iron_ingot", 16),
        ],
        look: (0., -0.45),
        scene: Scene::Flat(infusion::build),
    },
    Trial {
        id: "life_altar",
        creative: false,
        flying: false,
        top_tier: false,
        items: &[("organic_waste", 32), ("stone", 16), ("quartz", 8)],
        look: (0., -0.45),
        scene: Scene::Flat(life::build),
    },
];
