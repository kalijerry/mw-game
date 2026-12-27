//! 跃迁门扇区件要的厂房成品，生存里沿整厂工序都做得出来。

use std::collections::BTreeSet;

use mw_content::survival::reachable;
use mw_items::{ItemStack, Kind, Recipe};

const GOODS: [&str; 14] = [
    "concrete",
    "plate_steel",
    "profile_aluminum",
    "substrate_glass",
    "copper_busbar",
    "battery_pack_t2",
    "solar_panel_t3",
    "plate_rubber",
    "ic_g4",
    "control_board_t5",
    "display_panel_fine",
    "server_node",
    "robot_builder",
    "rocket_carrier",
];

#[test]
fn warp_sector_factory_goods_are_producible() {
    let (items, mut recipes) = mw_content::endgame_items().unwrap();
    // `made` 记整厂工序出过的料；有的中间料只在厂里流转，物品表里没有。
    // 石灰石和铝土矿是世界里直接挖的。
    let mut made: BTreeSet<String> = ["limestone", "ore_bauxite"].map(String::from).into();
    loop {
        let have = reachable(&items, &recipes, |_| true).unwrap();
        let mut added = false;
        for step in mw_factory_host::plant_steps() {
            let ready = |k: &str| have.contains(k) || made.contains(k);
            if !step.inputs.iter().all(|(k, _)| ready(k)) {
                continue;
            }
            for &(out, count) in step.outputs {
                if !made.insert(out.to_owned()) {
                    continue;
                }
                added = true;
                let Some(id) = items.id(out) else {
                    continue;
                };
                recipes
                    .add(Recipe {
                        id: format!("plant_{out}"),
                        station: "hand".to_owned(),
                        kind: Kind::Process {
                            inputs: Vec::new(),
                            time_ms: 1,
                            energy: 0,
                        },
                        output: ItemStack::new(id, count),
                    })
                    .unwrap();
            }
        }
        if !added {
            let lost: Vec<_> = GOODS
                .iter()
                .filter(|g| !have.contains(**g) && !made.contains(**g))
                .collect();
            let short: BTreeSet<_> = mw_factory_host::plant_steps()
                .flat_map(|s| s.inputs.iter().map(|i| i.0))
                .filter(|k| !have.contains(*k) && !made.contains(*k))
                .collect();
            assert!(
                lost.is_empty(),
                "厂房成品做不出来：{lost:?}；缺料 {short:?}"
            );
            return;
        }
    }
}
