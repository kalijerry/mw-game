//! “仓储与指挥”类的试玩场景。

use crate::{hosted::Hosted, monitor, rail, simple, storage, Scene, Trial};

pub(super) const TRIALS: &[Trial] = &[
    Trial {
        id: "storage",
        creative: false,
        flying: false,
        top_tier: false,
        items: &[
            ("vault_tool_pocket", 1),
            ("vault_tool_probe", 1),
            ("cobble", 32),
            ("conveyor", 8),
            ("robot_arm", 2),
            ("plank", 64),
            ("vault_disk_1", 1),
        ],
        look: (0., -0.3),
        scene: Scene::Hosted(Hosted::standing(storage::storage, 0, 0)),
    },
    Trial {
        id: "rail",
        creative: false,
        flying: false,
        top_tier: false,
        items: &[("gravel", 16), ("rail_wagon_bulk", 2), ("coal", 64)],
        look: (0., -0.25),
        scene: Scene::Hosted(Hosted::standing(rail::lines, -6, -2)),
    },
    Trial {
        id: "console",
        creative: true,
        flying: false,
        top_tier: false,
        items: &[("dirt", 64), ("cobble", 64)],
        look: (0., -0.35),
        scene: Scene::Hosted(Hosted::standing(simple::console, 0, 0)),
    },
    Trial {
        id: "monitor",
        creative: true,
        flying: false,
        top_tier: false,
        items: &[("camera_probe", 4), ("monitor_screen", 16)],
        look: (0., 0.),
        scene: Scene::Hosted(Hosted::standing(monitor::build, 0, 0)),
    },
];
