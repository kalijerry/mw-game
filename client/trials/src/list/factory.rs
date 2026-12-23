//! “工厂厂区”类的试玩场景。

use crate::{hosted::Hosted, scenes, Scene, Trial};

pub(super) const TRIALS: &[Trial] = &[
    Trial {
        id: "nuclear",
        creative: true,
        flying: true,
        top_tier: false,
        items: &[],
        look: (0., -0.2),
        scene: Scene::Flat(scenes::nuclear),
    },
    Trial {
        id: "steam",
        creative: false,
        flying: false,
        top_tier: false,
        items: &[("coal", 64), ("copper_ore", 64)],
        look: (0.3, -0.2),
        scene: Scene::Hosted(Hosted::standing(crate::steam::build, -2, -3)),
    },
    Trial {
        id: "battery",
        creative: true,
        flying: false,
        top_tier: false,
        items: &[],
        look: (std::f32::consts::FRAC_PI_2, -0.1),
        scene: Scene::Flat(scenes::battery),
    },
    Trial {
        id: "car",
        creative: true,
        flying: false,
        top_tier: false,
        items: &[("vehicle_kit_car", 1), ("vehicle_kit_truck", 1)],
        look: (-0.4, 0.),
        scene: Scene::Flat(scenes::car),
    },
    Trial {
        id: "car_campus",
        creative: true,
        flying: false,
        top_tier: false,
        items: &[("vehicle_kit_car", 1), ("vehicle_kit_digger", 1)],
        look: (0., 0.1),
        scene: Scene::Flat(scenes::car_campus),
    },
    Trial {
        id: "ship_campus",
        creative: true,
        flying: false,
        top_tier: false,
        items: &[("vehicle_kit_boat", 2)],
        look: (0.7, 0.1),
        scene: Scene::Flat(scenes::ship_campus),
    },
    Trial {
        id: "port",
        creative: true,
        flying: false,
        top_tier: false,
        items: &[],
        look: (2.2, 0.1),
        scene: Scene::Flat(scenes::port),
    },
    Trial {
        id: "water",
        creative: true,
        flying: false,
        top_tier: false,
        items: &[],
        look: (-0.7, 0.05),
        scene: Scene::Flat(scenes::water),
    },
    Trial {
        id: "solar",
        creative: true,
        flying: false,
        top_tier: false,
        items: &[],
        look: (-0.7, 0.05),
        scene: Scene::Flat(scenes::solar),
    },
    Trial {
        id: "silicon",
        creative: true,
        flying: false,
        top_tier: false,
        items: &[],
        look: (-0.7, 0.05),
        scene: Scene::Flat(scenes::silicon),
    },
    Trial {
        id: "display",
        creative: true,
        flying: false,
        top_tier: false,
        items: &[],
        look: (-0.7, 0.05),
        scene: Scene::Flat(scenes::display),
    },
    Trial {
        id: "robot_campus",
        creative: true,
        flying: false,
        top_tier: false,
        items: &[("robot_carrier", 4), ("robot_builder", 2), ("brick", 256)],
        look: (0., 0.),
        scene: Scene::Flat(scenes::robot_campus),
    },
    Trial {
        id: "rocket",
        creative: true,
        flying: false,
        top_tier: false,
        items: &[],
        look: (0.86, 0.28),
        scene: Scene::Flat(scenes::rocket),
    },
    Trial {
        id: "air_campus",
        creative: true,
        flying: false,
        top_tier: false,
        items: &[("vehicle_kit_plane", 2)],
        look: (-0.7, 0.05),
        scene: Scene::Flat(scenes::air_campus),
    },
    Trial {
        id: "package_campus",
        creative: true,
        flying: false,
        top_tier: false,
        items: &[],
        look: (0.15, 0.12),
        scene: Scene::Flat(scenes::package_campus),
    },
    Trial {
        id: "datacenter",
        creative: true,
        flying: false,
        top_tier: false,
        items: &[],
        look: (0.0, 0.0),
        scene: Scene::Flat(scenes::datacenter),
    },
    Trial {
        id: "alum_campus",
        creative: true,
        flying: false,
        top_tier: false,
        items: &[],
        look: (0., 0.15),
        scene: Scene::Flat(scenes::alum_campus),
    },
    Trial {
        id: "alum",
        creative: true,
        flying: false,
        top_tier: false,
        items: &[],
        look: (std::f32::consts::FRAC_PI_2, -0.1),
        scene: Scene::Flat(scenes::alum),
    },
    Trial {
        id: "glass_campus",
        creative: true,
        flying: false,
        top_tier: false,
        items: &[],
        look: (0., 0.15),
        scene: Scene::Flat(scenes::glass_campus),
    },
    Trial {
        id: "glass",
        creative: false,
        flying: false,
        top_tier: false,
        items: &[],
        look: (std::f32::consts::FRAC_PI_2, -0.1),
        scene: Scene::Flat(glass),
    },
    Trial {
        id: "cement",
        creative: false,
        flying: false,
        top_tier: false,
        items: &[],
        look: (std::f32::consts::FRAC_PI_2, -0.1),
        scene: Scene::Flat(cement),
    },
    Trial {
        id: "refinery",
        creative: true,
        flying: true,
        top_tier: false,
        items: &[],
        look: (1.31, -0.2),
        scene: Scene::Flat(scenes::refinery),
    },
    Trial {
        id: "copper_campus",
        creative: true,
        flying: false,
        top_tier: false,
        items: &[],
        look: (0., 0.15),
        scene: Scene::Flat(scenes::copper_campus),
    },
    Trial {
        id: "copper",
        creative: true,
        flying: false,
        top_tier: false,
        items: &[],
        look: (std::f32::consts::FRAC_PI_2, 0.),
        scene: Scene::Flat(copper),
    },
    Trial {
        id: "catalyst",
        creative: true,
        flying: false,
        top_tier: false,
        items: &[],
        look: (0., 0.15),
        scene: Scene::Hosted(Hosted::standing(scenes::catalyst, 0, 0)),
    },
    Trial {
        id: "steel",
        creative: true,
        flying: true,
        top_tier: false,
        items: &[],
        look: (1.43, 0.1),
        scene: Scene::Flat(steel),
    },
    Trial {
        id: "pcb",
        creative: true,
        flying: false,
        top_tier: false,
        items: &[],
        look: (0., -0.1),
        scene: Scene::Flat(pcb),
    },
    Trial {
        id: "highbay",
        creative: true,
        flying: false,
        top_tier: false,
        items: &[],
        look: (std::f32::consts::PI, 0.),
        scene: Scene::Hosted(Hosted::standing(scenes::highbay, 1, -1)),
    },
];

/// 玻璃厂房样板，备好料正在出玻璃。进场站在过道西头朝东看。
/// 水泥车间样板，备好料正在出混凝土。进场站在两排设备之间的过道西头。
fn cement(game: &mut mw_play::VoxelGame) -> Result<(), String> {
    scenes::running_hall(game, "cement-shop", [3, 1, 13])
}

fn glass(game: &mut mw_play::VoxelGame) -> Result<(), String> {
    scenes::running_hall(game, "glass-hall", [3, 1, 14])
}

/// 铜厂房样板，备好料正在出铜线和铜箔。进场站在门内过道上朝东看。
fn copper(game: &mut mw_play::VoxelGame) -> Result<(), String> {
    scenes::running_hall(game, "copper-hall", [6, 1, 13])
}

/// 整座钢铁厂，备好料正在出钢板。进场悬在厂房西头的过道上空朝东看。
fn steel(game: &mut mw_play::VoxelGame) -> Result<(), String> {
    scenes::running_hall(game, "works-hall", [4, 7, 30])
}

/// 电路板厂房，备好料正在出控制板。进场站在南墙外的洁净门前，朝北看进去。
fn pcb(game: &mut mw_play::VoxelGame) -> Result<(), String> {
    scenes::running_hall(game, "pcb-hall", [30, 1, 30])
}
