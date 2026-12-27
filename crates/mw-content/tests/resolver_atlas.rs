//! 从样本、致密核与现有部件推到六族重构。两条路线独立核对耗电和产量。
use mw_content::endgame_recipes::endgame_recipes;
use std::collections::BTreeSet;

#[test]
fn reconstruct_all_families_with_chips_or_an_array() {
    let recipes = endgame_recipes().unwrap();
    let mut have: BTreeSet<_> = [
        "glass",
        "powder_quartz",
        "plate_steel",
        "iron_plate",
        "resolver_medium_in",
        "resolver_medium_out",
        "plate_titanium",
        "resolver_shell_t3",
        "resolver_output_port",
        "circuit",
        "control_board_t3",
        "star_mark_crystal",
        "ic_g2",
        "particle_collector",
        "stellar_particle",
        "cable_t3",
        "stone",
        "wire",
        "dense_core_iron",
        "dense_core_gold",
        "dense_core_quartz",
        "dense_core_basalt",
        "dense_core_resin",
        "dense_core_coal",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect();
    have.extend((1..=7).map(|n| format!("region_sample_t{n}")));
    let steps = recipes
        .iter()
        .filter(|r| r["id"].as_str().unwrap().starts_with("shardm_atlas_"));
    for r in steps {
        assert_eq!(r["station"], "assembler");
        assert!(r["energy"].as_u64().unwrap() > 0);
        for part in r["inputs"].as_array().unwrap() {
            assert!(have.contains(part["item"].as_str().unwrap()), "{part}");
        }
        have.insert(r["output"]["item"].as_str().unwrap().to_owned());
    }
    for (i, (family, metal)) in [
        ("base_metal", "nickel"),
        ("rare_metal", "platinum"),
        ("crystal", "silver"),
        ("mineral", "chromium"),
        ("polymer", "titanium"),
        ("energy", "tungsten"),
    ]
    .into_iter()
    .enumerate()
    {
        let find = |k: &str| {
            recipes
                .iter()
                .find(|r| r["id"] == format!("shardm_atlas_{k}"))
                .unwrap()
        };
        let stamp = format!("dense_atlas_stamp_{family}");
        assert_eq!(
            find(&stamp)["inputs"][1]["item"],
            format!("region_sample_t{}", i + 1)
        );
        for (mode, count, energy, processor) in [
            ("restore", 8, 600, "ic_g2"),
            ("array", 64, 1800, "particle_array_controller"),
        ] {
            let row = find(&format!("{mode}_{family}"));
            // 钨和铂只还原到氧化钨、铂粉，仍要过时代入口设备。
            let made = match metal {
                "tungsten" => "tungsten_oxide".to_string(),
                "platinum" => "powder_platinum".to_string(),
                _ => format!("ingot_{metal}"),
            };
            assert_eq!(row["output"]["item"], made);
            assert_eq!(row["output"]["count"], count);
            assert_eq!(row["energy"], energy);
            assert_eq!(row["inputs"][0]["item"], stamp);
            assert_eq!(row["inputs"][1]["item"], "star_mark_crystal");
            assert_eq!(row["inputs"][2]["item"], processor);
        }
    }
}
