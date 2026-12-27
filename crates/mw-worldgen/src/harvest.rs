//! 地形生成方块的采集门槛映射。

use mw_world::{HarvestReq, ToolKind};

/// 只让挖得更快、不设门槛的顺手工具。
const fn easier(kind: ToolKind) -> Option<HarvestReq> {
    Some(HarvestReq { kind, min_tier: 0 })
}

const fn pick(min_tier: u8) -> Option<HarvestReq> {
    Some(HarvestReq {
        kind: ToolKind::Pickaxe,
        min_tier,
    })
}

/// 需要主手剪刀才能完整回收的原植物；普通清理另行结算常规或概率产物。
const fn shears() -> Option<HarvestReq> {
    Some(HarvestReq {
        kind: ToolKind::Shears,
        min_tier: 1,
    })
}

/// 按不含命名空间的方块名返回其采集门槛。
pub(crate) fn harvest_req(name: &str) -> Option<HarvestReq> {
    match name {
        "stone" | "deep_stone" | "limestone" | "sandstone" | "moss_stone" | "cooled_basalt"
        | "volcanic_glass" | "ore_coal" | "ore_copper" | "ore_tin" | "ore_sulfur"
        | "ore_bauxite" | "ore_scatter_home" => pick(1),
        "ore_iron" | "ore_zinc" | "ore_quartz" | "ore_gold" | "ore_lead" | "ore_silver"
        | "ore_scatter_near" | "ore_fluorite" | "ore_apatite" => pick(2),
        "ore_nickel" | "ore_tungsten" | "ore_chromium" | "ore_titanium" | "ore_scatter_far"
        | "clump_ore_a" | "clump_ore_b" => pick(3),
        "ore_uranium" | "ore_iridium" | "ore_scatter_deep" | "ore_scatter_belt" | "clump_ore_c"
        | "clump_ore_d" => pick(4),
        "dirt" | "grass" | "topsoil_loam" | "sand" | "red_sand" | "gravel" | "snow" | "clay" => {
            easier(ToolKind::Shovel)
        }
        "log" => easier(ToolKind::Axe),
        _ if name.starts_with("log_") => easier(ToolKind::Axe),
        "leaves" | "grass_tuft" | "tall_grass" => shears(),
        _ if name.starts_with("leaves_") => shears(),
        "leaf_vine" => easier(ToolKind::Shears),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::palette::Palette;
    use mw_world::{BlockRegistry, Registry};

    #[test]
    fn terrain_harvest_requirements_match_spec() {
        let mut reg = Registry::new();
        let p = Palette::register(&mut reg).unwrap();
        let req = |id| reg.harvest(id);
        let t1 = pick(1);
        let t2 = pick(2);
        let t3 = pick(3);

        for id in [
            p.stone,
            p.decor.deep_stone,
            p.decor.limestone,
            p.decor.sandstone,
            p.decor.moss_stone,
            p.lava.basalt,
            p.lava.glass,
        ] {
            assert_eq!(req(id), t1, "{}", reg.def(id).unwrap().name);
        }
        for (name, expect) in [
            ("coal", t1),
            ("copper", t1),
            ("tin", t1),
            ("sulfur", t1),
            ("iron", t2),
            ("zinc", t2),
            ("quartz", t2),
            ("nickel", t3),
        ] {
            let id = reg.lookup(&format!("base:ore_{name}")).unwrap();
            assert_eq!(req(id), expect, "ore_{name}");
        }
        let t4 = pick(4);
        for (name, expect) in [
            ("ore_bauxite", t1),
            ("ore_gold", t2),
            ("ore_lead", t2),
            ("ore_silver", t2),
            ("ore_chromium", t3),
            ("ore_titanium", t3),
            ("ore_tungsten", t3),
            ("ore_uranium", t4),
            ("ore_iridium", t4),
            ("ore_scatter_home", t1),
            ("ore_scatter_near", t2),
            ("ore_scatter_far", t3),
            ("ore_scatter_deep", t4),
            ("ore_scatter_belt", t4),
            ("clump_ore_a", t3),
            ("clump_ore_b", t3),
            ("clump_ore_c", t4),
            ("clump_ore_d", t4),
        ] {
            assert_eq!(harvest_req(name), expect, "{name}");
        }
        for id in [p.dirt, p.grass, p.sand, p.gravel, p.snow] {
            assert_eq!(
                req(id),
                easier(ToolKind::Shovel),
                "{}",
                reg.def(id).unwrap().name
            );
        }
        assert_eq!(req(p.log), easier(ToolKind::Axe));
        assert_eq!(req(p.leaves), shears());
        let leaves_birch = reg.lookup("base:leaves_birch").unwrap();
        assert_eq!(req(leaves_birch), shears());
        let grass_tuft = reg.lookup("base:grass_tuft").unwrap();
        assert_eq!(req(grass_tuft), shears());
        let tall_grass = reg.lookup("base:tall_grass").unwrap();
        assert_eq!(req(tall_grass), shears());
        let leaf_vine = reg.lookup("base:leaf_vine").unwrap();
        assert_eq!(req(leaf_vine), easier(ToolKind::Shears));
        let snow_layer = reg.lookup(mw_world::SNOW_LAYER).unwrap();
        assert_eq!(req(snow_layer), None);
        assert_eq!(reg.break_ms(snow_layer), 0);
        assert_eq!(req(p.snow), easier(ToolKind::Shovel));
    }
}
