//! 资源包的三维模型接进方块表和贴图槽位。

mod links;

pub use links::conduit_group;
#[cfg(feature = "factory")]
pub use links::link_machines;
#[cfg(feature = "vault")]
pub use links::link_vault_lines;
use links::{link_fences, link_signals};
use mw_scene::voxel::{models::Models, resource::Render};
use mw_world::{BlockRegistry, Registry, Shape, StateKind};

/// 同名方块始终应用模型。只忽略资源包明确标注、对应玩法包未启用的缺失项。
pub fn apply(
    registry: &mut Registry,
    models: &Models,
    registered_factory: bool,
    registered_vault: bool,
) -> Result<Vec<String>, String> {
    let mut unknown = Vec::new();
    // 没启用玩法包时查不到的花草直接略过。
    for (name, bounds) in &models.crosses {
        if let Some(id) = registry.lookup(name) {
            registry.set_shape(id, Shape::Cross(*bounds))?;
        }
    }
    for (name, shape) in &models.shapes {
        if let Some(id) = registry.lookup(name) {
            registry.set_shape(id, Shape::Parts(shape.clone()))?;
            // 有厚度的模型挡不满一整格，后面的面和光都要保留，否则脚下会露黑洞。
            registry.update(id, |def| def.opaque = false)?;
            // 按轴摆的方块（传动轴）各方向同一个模型，臂按轴向画。
            let axis = registry.state(id).filter(|s| s.kind == StateKind::Axis);
            for turn in axis.iter().flat_map(|s| 1..s.kind.variants()) {
                let other = mw_world::BlockId(id.0 + u32::from(turn));
                registry.set_shape(other, Shape::Parts(shape.clone()))?;
                registry.update(other, |def| def.opaque = false)?;
            }
            continue;
        }
        match models.feature(name) {
            Some("factory") if !registered_factory => {}
            Some("vault") if !registered_vault => {}
            // 牧场是可选的玩法包，没启用时查不到是正常的。
            Some("husbandry") => {}
            _ => unknown.push(name.clone()),
        }
    }
    for (name, finish) in &models.finishes {
        if let Some(id) = registry.lookup(name) {
            registry.update(id, |def| {
                def.finish = *finish;
                // 花瓣会随风摆动，茎要跟着一起动。
                def.waving |= finish.petals.is_some();
            })?;
        }
    }
    // 贴图带透明的方块不能剔掉邻面，否则透过叶缝和玻璃会看到黑洞。
    for (name, render) in &models.see_through {
        if let Some(id) = registry.lookup(name) {
            registry.update(id, |def| {
                def.opaque = false;
                def.translucent |= *render == Render::Translucent;
            })?;
        }
    }
    crate::rig_stands::hide_blocks(registry, models)?;
    link_fences(registry)?;
    link_signals(registry)?;
    Ok(unknown)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_items::Category;
    use mw_scene::voxel::parts_spec::Templates;
    use std::collections::BTreeSet;

    fn pack_models() -> Models {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/packs/default/");
        let read = |f: &str| std::fs::read_to_string(format!("{dir}{f}")).unwrap();
        let templates = Templates::parse(&read("models/templates.json")).unwrap();
        Models::from_pack(
            &templates,
            &mw_pack_index::blocks_json(std::path::Path::new(dir)).unwrap(),
            &conduit_group,
        )
        .unwrap()
    }

    #[test]
    fn missing_models_follow_metadata_even_when_geometry_is_shared() {
        let templates = Templates::parse(
            r#"{"templates":{"box":{"params":[],"boxes":[
                {"from":[0,0,0],"to":[8,8,8],"faces":{"all":"stone"}}
            ]}}}"#,
        )
        .unwrap();
        let blocks = r#"{"blocks":{
            "test:a":{"feature":"factory","parts":{"template":"box"}},
            "test:b":{"feature":"vault","parts":{"template":"box"}},
            "test:c":{"feature":"unknown","parts":{"template":"box"}},
            "test:d":{"parts":{"template":"box"}}
        }}"#;
        let models = Models::from_pack(&templates, blocks, &conduit_group).unwrap();
        let missing =
            |factory, vault| apply(&mut Registry::new(), &models, factory, vault).unwrap();
        assert_eq!(missing(false, false), ["test:c", "test:d"]);
        assert_eq!(missing(true, false), ["test:a", "test:c", "test:d"]);
        assert_eq!(
            missing(true, true),
            ["test:a", "test:b", "test:c", "test:d"]
        );
    }

    #[test]
    fn see_through_tiles_keep_the_faces_behind_them() {
        let mut models = pack_models();
        models
            .add_finishes(
                r#"{"blocks":{"base:stone":{"faces":{"all":"stone"}},
                    "base:planks":{"render":"cutout","faces":{"all":"a"}},
                    "base:dirt":{"render":"translucent","faces":{"all":"b"}}}}"#,
            )
            .unwrap();
        let (mut registry, _, _) =
            crate::registry_setup::build_with(&Default::default(), false, false, &[]).unwrap();
        apply(&mut registry, &models, false, false).unwrap();
        let look = |name| {
            let def = registry.def(registry.lookup(name).unwrap()).unwrap();
            (def.opaque, def.translucent)
        };
        assert_eq!(look("base:stone"), (true, false));
        assert_eq!(look("base:planks"), (false, false));
        assert_eq!(look("base:dirt"), (false, true));
    }

    #[test]
    fn default_pack_models_produce_no_false_warnings_without_factory() {
        let models = pack_models();
        let (mut registry, _, _) =
            crate::registry_setup::build_with(&Default::default(), false, false, &[]).unwrap();
        let warnings = apply(&mut registry, &models, false, false).unwrap();
        assert!(warnings.is_empty(), "意外缺失的模型告警：{warnings:?}");
    }

    #[cfg(all(feature = "factory", feature = "vault"))]
    #[test]
    fn default_pack_model_features_match_actual_registration() {
        let models = pack_models();
        let registry = |factory, vault| {
            crate::registry_setup::build_with(&Default::default(), factory, vault, &[])
                .unwrap()
                .0
        };
        let sandbox = registry(false, false);
        let factory = registry(true, false);
        let full = registry(true, true);
        // 这里不装牧场包。
        let ours = |n: &&String| models.feature(n) != Some("husbandry");
        for name in models.shapes.iter().map(|(n, _)| n).filter(ours) {
            assert!(full.lookup(name).is_some(), "默认全特性缺失模型：{name}");
            let expected = if sandbox.lookup(name).is_some() {
                None
            } else if factory.lookup(name).is_some() {
                Some("factory")
            } else {
                Some("vault")
            };
            assert_eq!(models.feature(name), expected, "{name}");
        }
    }

    #[test]
    fn base_items_expose_devices_and_core_recipe_stations() {
        let (items, recipes) = crate::default_items().unwrap();
        let devices: BTreeSet<&str> = items
            .ids()
            .filter(|&id| items.get(id).category == Category::Device)
            .map(|id| items.get(id).key.as_str())
            .collect();
        for key in ["furnace", "workbench", "chest"] {
            assert!(devices.contains(key), "缺少设备 {key}：{devices:?}");
        }
        let stations: BTreeSet<&str> = recipes.all().iter().map(|r| r.station.as_str()).collect();
        for station in ["hand", "workbench", "furnace"] {
            assert!(
                stations.contains(station),
                "缺少配方站 {station}：{stations:?}"
            );
        }
        #[cfg(not(feature = "factory"))]
        assert_eq!(
            stations,
            ["furnace", "hand", "workbench"].into_iter().collect()
        );
        #[cfg(feature = "factory")]
        assert!(stations.len() > 3, "默认构建应保留工厂配方站：{stations:?}");
    }

    #[cfg(feature = "factory")]
    #[test]
    fn machines_accept_conduit_arms_but_conduits_do_not_need_to() {
        let models = pack_models();
        let (registry, _, _) =
            crate::registry_setup::build_with(&models, true, false, &[]).unwrap();
        let groups = |n: &str| {
            registry
                .def(registry.lookup(n).unwrap_or_else(|| panic!("{n}")))
                .unwrap()
                .link_groups
        };
        let shaft_bit = 1 << mw_world::STRAIGHT_GROUP;
        assert_eq!(groups("base:press"), 0b011 | shaft_bit);
        assert_eq!(groups("base:generator"), 0b001);
        assert_eq!(groups("base:cable"), 0);
        // 传动轴自成直传组：接得了动力的方块才接它的臂，发电机和电缆不接。
        let shaft = registry.def(registry.lookup("base:drive_shaft").unwrap());
        let mw_world::Shape::Parts(shaft) = &shaft.unwrap().shape else {
            panic!("传动轴不是连接件");
        };
        assert_eq!(shaft.arms().unwrap().group, mw_world::STRAIGHT_GROUP);
        for takes in [
            "base:gearbox",
            "base:press",
            "base:waterwheel_t0",
            "base:wind_hub",
            "base:battery",
        ] {
            assert!(groups(takes) & shaft_bit != 0, "{takes} 应接传动轴");
        }
        for not in ["base:generator", "base:cable", "base:stone"] {
            assert_eq!(groups(not) & shaft_bit, 0, "{not} 不该接传动轴");
        }
        // 低三位依次是电缆、物品管、流体管。
        assert_eq!(groups("base:gearbox") & 0b111, 0);
        assert_eq!(groups("base:plant_wall") & 0b111, 0);
        assert_eq!(groups("base:plant_filter_t1") & 0b111, 0);
        assert_eq!(groups("base:mine_fan") & 0b111, 0);
        assert_eq!(groups("base:chest") & 0b111, 0b010);
        assert_eq!(groups("base:chest_vacuum") & 0b111, 0);
        assert_eq!(groups("base:tank") & 0b111, 0b100);
        assert_eq!(groups("base:waterwheel_t0") & 0b111, 0b001);
        assert_eq!(groups("base:port_energy_t1") & 0b111, 0b001);
        assert_eq!(groups("base:kiln_port") & 0b111, 0b001);
        assert_eq!(groups("base:port_item_in") & 0b111, 0b010);
        assert_eq!(groups("base:port_supply") & 0b111, 0b010);
        assert_eq!(groups("base:port_fluid_in_t1") & 0b111, 0b100);
        assert_eq!(groups("base:process_sample_ctrl") & 0b111, 0b110);
        assert_eq!(groups("base:gas_generator_t1") & 0b111, 0b101);
        assert_eq!(groups("base:steam_engine_t0") & 0b111, 0b100);
        assert_eq!(groups("base:camera_probe") & 0b111, 0b001);
    }

    #[cfg(feature = "vault")]
    #[test]
    fn dyed_vault_lines_show_arms_only_to_the_same_color_or_undyed() {
        let models = pack_models();
        let (registry, _, _) = crate::registry_setup::build_with(&models, true, true, &[]).unwrap();
        let def = |n: &str| registry.def(registry.lookup(n).unwrap()).unwrap();
        let shows = |a: &str, b: &str| {
            let group = |n: &str| match &def(n).shape {
                mw_world::Shape::Parts(p) => p.arms().unwrap().group,
                _ => panic!("{n} 不是连接件"),
            };
            group(a) == group(b) || def(b).link_groups & (1 << group(a)) != 0
        };
        let (plain, red) = ("base:vault_line_light", "base:vault_line_light_red");
        let (red_trunk, blue) = ("base:vault_line_trunk_red", "base:vault_line_light_blue");
        assert!(shows(plain, red) && shows(red, plain) && shows(red, red_trunk));
        assert!(!shows(red, blue) && !shows(blue, red));
        for takes in [
            "base:vault_hub_core",
            "base:vault_rack",
            "base:vault_port_ext",
        ] {
            // 第 3、4 位是没染色和红色的线。
            assert_eq!(def(takes).link_groups & 0b11000, 0b11000, "{takes}");
        }
        for not in ["base:chest", "base:press", "base:vault_proc_core_t1"] {
            assert_eq!(
                def(not).link_groups & (0b111_1111 << 3),
                0,
                "{not} 不该接库网线"
            );
        }
    }
}
