//! “生物与爆炸”类的试玩场景。

use crate::{archery, creatures, hosted::Hosted, simple, Scene, Trial};

pub(super) const TRIALS: &[Trial] = &[
    Trial {
        id: "creatures",
        creative: true,
        flying: false,
        top_tier: false,
        items: &[("wooden_sword", 1)],
        look: (0., -0.2),
        scene: Scene::Hosted(Hosted::standing(creatures::build, 0, 0)),
    },
    Trial {
        id: "archery",
        creative: false,
        flying: false,
        top_tier: false,
        items: &[
            ("bow", 1),
            ("crossbow", 1),
            ("arrow_flint", 64),
            ("arrow_bronze", 64),
            ("arrow_steel", 64),
        ],
        look: (0., 0.),
        scene: Scene::Hosted(Hosted::standing(archery::build, 0, 0)),
    },
    Trial {
        id: "blast",
        creative: false,
        flying: false,
        top_tier: true,
        items: &[("torch", 8), ("tnt", 32)],
        look: (0., 0.),
        scene: Scene::Hosted(Hosted::standing(simple::blast, 0, 0)),
    },
    Trial {
        id: "blast_1k",
        creative: true,
        flying: false,
        top_tier: true,
        items: &[("torch", 1)],
        look: (0., -0.5),
        scene: Scene::Hosted(Hosted::standing(simple::blast_1k, 0, 0)),
    },
    Trial {
        id: "blast_10k",
        creative: true,
        flying: false,
        top_tier: true,
        items: &[("torch", 1)],
        look: (0., -0.5),
        scene: Scene::Hosted(Hosted::standing(simple::blast_10k, 0, 0)),
    },
    Trial {
        id: "blast_50k",
        creative: true,
        flying: false,
        top_tier: true,
        items: &[("torch", 1)],
        look: (0., -0.5),
        scene: Scene::Hosted(Hosted::standing(simple::blast_50k, 0, 0)),
    },
];
