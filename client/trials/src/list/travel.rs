//! “载具与远行”类的试玩场景。

use crate::{hosted::Hosted, scenes, Scene, Trial};

pub(super) const TRIALS: &[Trial] = &[
    Trial {
        id: "vehicles",
        creative: true,
        flying: false,
        top_tier: false,
        items: &[],
        look: (0., -0.1),
        scene: Scene::Hosted(Hosted::standing(scenes::vehicles, -2, 0)),
    },
    Trial {
        id: "naval",
        creative: true,
        flying: false,
        top_tier: false,
        items: &[
            ("shell_heavy_ap", 32),
            ("shell_heavy_he", 16),
            ("shell_light_ap", 32),
            ("shell_light_he", 16),
            ("hull_hammer", 1),
            ("welding_torch", 1),
            ("iron_hull_riveted", 32),
        ],
        look: (0., -0.15),
        scene: Scene::Hosted(Hosted {
            build: crate::naval::naval,
            feet: [
                0.5,
                crate::hosted::DECK_FEET + crate::naval::PIER as f32,
                1.5,
            ],
            sweep: false,
        }),
    },
    Trial {
        id: "voyage",
        creative: false,
        flying: false,
        top_tier: false,
        items: &[
            ("iron_pick", 1),
            ("coke", 128),
            ("voyage_drill", 2),
            ("voyage_mast", 4),
            ("voyage_strut", 8),
            ("voyage_cargo_console", 1),
            ("voyage_pad", 9),
            ("voyage_rail", 12),
            ("voyage_pod", 1),
        ],
        look: (0., -0.1),
        scene: Scene::Hosted(Hosted::standing(scenes::voyage, 0, 0)),
    },
];
