//! 分阶段真实世界源可达性校验：禁止把库网、远外域与终局站点产物直接偷渡进本土起点。
//!
//! 核对顺序：
//! 芯片按 `PLANT_CHIPS` 当外部供料。
//!
//! 1. 本土（`HOME_RAW`）：能做出铝/钛/硅、铂副产、五档组件、铸造控制器、`order_terminal_t1` 与远行舱原料；
//!    此时库网成品、钨及六/七档组件仍不可达。
//! 2. 本土 + 库网（`VAULT_RAW`）：库网自动存储与合成终端可达；钨及六/七档组件仍不可达。
//! 3. 本土 + 库网 + 远外域（`FAR_RAW`）：钨及六档组件、微粒收集器可达；七档组件仍不可达。
//! 4. 补入微粒收集器产物（`SITE_RAW`）：七档组件可达；另核对 `whole_machines` 的 59 件厂内料均已登记。

use std::collections::BTreeSet;

use mw_content::survival::{reachable_from, FAR_RAW, HOME_RAW, PLANT_CHIPS, SITE_RAW, VAULT_RAW};
use mw_items::{ItemRegistry, RecipeRegistry};

fn words<'a>(groups: &[&'a str]) -> Vec<&'a str> {
    groups.iter().flat_map(|g| g.split_whitespace()).collect()
}

fn reach(items: &ItemRegistry, recipes: &RecipeRegistry, groups: &[&str]) -> BTreeSet<String> {
    reachable_from(items, recipes, words(groups), |_| true).unwrap()
}

#[test]
fn tier5_boards_cannot_be_made_without_chips() {
    let (items, recipes) = mw_content::default_items().unwrap();
    let all = [HOME_RAW, VAULT_RAW, FAR_RAW, SITE_RAW];
    assert_none(
        &reach(&items, &recipes, &all),
        &["control_board_t5", "control_board_t6", "control_board_t7"],
        "没有芯片",
    );
}

fn assert_all(have: &BTreeSet<String>, keys: &[&str], stage: &str) {
    let missing: Vec<_> = keys
        .iter()
        .copied()
        .filter(|k| !have.contains(*k))
        .collect();
    assert!(missing.is_empty(), "{stage} 不可达：{missing:?}");
}

fn assert_none(have: &BTreeSet<String>, keys: &[&str], stage: &str) {
    let leaked: Vec<_> = keys.iter().copied().filter(|k| have.contains(*k)).collect();
    assert!(leaked.is_empty(), "{stage} 不应偷渡可达：{leaked:?}");
}

#[test]
fn home_stage_reaches_tier5_and_voyage_inputs_without_smuggling() {
    let (items, recipes) = mw_content::default_items().unwrap();
    let home = reach(&items, &recipes, &[HOME_RAW, PLANT_CHIPS]);
    assert_all(
        &home,
        &[
            "ingot_aluminum",
            "plate_aluminum",
            "ingot_titanium",
            "plate_titanium",
            "boule_silicon",
            "solar_panel_t1",
            "ingot_platinum",
            "plate_platinum",
            "air_separator_t2",
            "foundry_controller_t3",
            "component_line_controller_t4",
            "component_line_controller_t5",
            "component_line_controller_t7",
            "order_terminal_t1",
            "casing_t5",
            "control_board_t5",
            "drive_t5",
            "actuator_t5",
            // 远行舱与远域钻塔 11 件配方仅依赖钛板、石头、五档机壳与五档控制板。
            "stone",
        ],
        "本土阶段",
    );
    assert_none(
        &home,
        &[
            "vault_term",
            "vault_term_craft",
            "vault_disk_4",
            "ore_tungsten",
            "ingot_tungsten",
            "component_line_controller_t6",
            "casing_t6",
            "casing_t7",
            "stellar_particle",
        ],
        "本土阶段",
    );
}

#[test]
fn vault_stage_unlocks_vault_network_but_not_far_tungsten() {
    let (items, recipes) = mw_content::default_items().unwrap();
    // 成品芯片由封装厂的厂房工序出，配方表里没有，这里当原料给；自动下单的部件要用它。
    let have = reach(&items, &recipes, &[HOME_RAW, VAULT_RAW, PLANT_CHIPS]);
    let without_chip = reach(&items, &recipes, &[HOME_RAW, VAULT_RAW]);
    assert_all(
        &without_chip,
        &["vault_term", "vault_term_craft", "vault_disk_4"],
        "没有封装厂时的存取",
    );
    assert_none(
        &without_chip,
        &["vault_term_card", "vault_assembler", "vault_port_feed"],
        "没有封装厂时的自动下单",
    );
    assert_all(
        &have,
        &[
            "vault_stamper",
            "vault_proc_path",
            "vault_proc_orch",
            "vault_term",
            "vault_term_craft",
            "vault_disk_4",
            "vault_term_card",
            "vault_assembler",
            "vault_port_feed",
            "vault_rcard_asm",
            "vault_rcard_proc",
            "order_terminal_t1",
        ],
        "库网阶段",
    );
    assert_none(
        &have,
        &[
            "ore_tungsten",
            "ingot_tungsten",
            "component_line_controller_t6",
            "casing_t6",
            "control_board_t6",
            "drive_t6",
            "actuator_t6",
            "casing_t7",
        ],
        "库网阶段",
    );
}

#[test]
fn far_stage_unlocks_tungsten_and_collector_before_stellar_particles() {
    let (items, recipes) = mw_content::default_items().unwrap();
    let have = reach(
        &items,
        &recipes,
        &[HOME_RAW, VAULT_RAW, FAR_RAW, PLANT_CHIPS],
    );
    assert_all(
        &have,
        &[
            "ingot_tungsten",
            "powder_tungsten",
            "plate_tungsten",
            "component_line_controller_t6",
            "casing_t6",
            "control_board_t6",
            "drive_t6",
            "actuator_t6",
            // 除 `casing_t7` 需 `stellar_particle` 外，其余七档组件以六档部件 + 铂（镍阳极泥副产）为原料。
            "control_board_t7",
            "drive_t7",
            "actuator_t7",
        ],
        "远外域阶段",
    );
    assert_none(&have, &["stellar_particle", "casing_t7"], "远外域阶段");

    // 微粒收集器只依赖五档组件，可在远外域阶段之前造出，故 SITE_RAW 有真实前置设备。
    let (end_items, end_recipes) = mw_content::endgame_items().unwrap();
    let end_home = reach(&end_items, &end_recipes, &[HOME_RAW, PLANT_CHIPS]);
    assert!(
        end_home.contains("particle_collector"),
        "微粒收集器前置应可达"
    );
}

#[test]
fn site_stage_unlocks_tier7_and_fluid_producers_exist() {
    let (items, recipes) = mw_content::default_items().unwrap();
    let have = reach(
        &items,
        &recipes,
        &[HOME_RAW, VAULT_RAW, FAR_RAW, SITE_RAW, PLANT_CHIPS],
    );
    assert_all(
        &have,
        &["casing_t7", "control_board_t7", "drive_t7", "actuator_t7"],
        "超越站点阶段",
    );

    let book = mw_content::station_book().unwrap();
    for (fluid, stations) in [
        (
            "molten_titanium",
            &["melter_t2", "foundry_controller_t3"][..],
        ),
        (
            "nitrogen",
            &["air_separator_t2", "air_separator_t3", "air_separator_t4"][..],
        ),
        (
            "molten_platinum",
            &["melter_t2", "foundry_controller_t3"][..],
        ),
    ] {
        let producers: Vec<_> = book
            .fluids()
            .iter()
            .filter(|r| r.fluids_out.iter().any(|(f, _)| f == fluid))
            .map(|r| r.station.as_str())
            .collect();
        assert!(
            stations.iter().all(|s| producers.contains(s)),
            "{fluid} 缺少预期产出工位，现有：{producers:?}"
        );
    }

    for (out, station) in [
        ("casing_t5", "foundry_controller_t3"),
        ("casing_blank_t6", "foundry_controller_t3"),
        ("casing_t6", "component_line_controller_t6"),
        ("drive_t6", "component_line_controller_t6"),
        ("actuator_t6", "component_line_controller_t6"),
        ("casing_t7", "foundry_controller_t3"),
        ("control_board_t7", "foundry_controller_t3"),
        ("drive_t5_prime", "run_in_bench"),
        ("drive_t7", "foundry_controller_t3"),
    ] {
        assert!(
            book.fluids()
                .iter()
                .any(|r| { r.station == station && r.items_out.iter().any(|(k, _)| k == out) }),
            "{out} 缺少 {station} 流体配方"
        );
    }
    // 六档控制板在组件线上总装（`assembly_t6`）。
    let piece = "control_board_t6";
    let id = items.id(piece).unwrap();
    assert!(
        recipes
            .makers(id)
            .iter()
            .any(|r| r.station == "component_line_controller_t6"),
        "{piece} 缺少组件线配方"
    );
    // 六档执行件是上面的恒温总装流体配方。
    for tier in [4u8, 5, 7] {
        let piece = format!("actuator_t{tier}");
        let station = format!("component_line_controller_t{tier}");
        let id = items.id(&piece).unwrap();
        assert!(
            recipes.makers(id).iter().any(|r| r.station == station),
            "{piece} 缺少 {station} 配方"
        );
    }
}

#[test]
fn whole_machine_goods_and_key_late_lines_are_registered() {
    let (items, _) = mw_content::default_items().unwrap();
    let (orbital, goods): (Vec<_>, Vec<_>) =
        mw_content::whole_machines::goods_keys().partition(|k| k.starts_with("orb_"));
    // 轨道料和厂内料一样只会增多，这里守住下限和不重名，不写死总数。
    // 下限：四组舱段各 4 件、两组补给各 3 件、三组实验各 4 件、两件标定成品。
    assert!(
        orbital.len() >= 4 * 4 + 2 * 3 + 3 * 4 + 2,
        "轨道料变少了：{}",
        orbital.len()
    );
    let unique: std::collections::BTreeSet<_> = orbital.iter().collect();
    assert_eq!(unique.len(), orbital.len(), "轨道料重名");
    assert!(
        goods.len() >= 172,
        "whole_machines 成品变少了：{}",
        goods.len()
    );
    let unique: std::collections::BTreeSet<_> = goods.iter().collect();
    assert_eq!(unique.len(), goods.len(), "whole_machines 成品重名");
    for key in [
        "server_node",
        "rocket_sounding",
        "rocket_carrier",
        "rocket_reusable",
        "rocket_booster_used",
        "fuselage_painted",
    ] {
        assert!(goods.contains(&key), "缺少预期厂内料 {key}");
    }
    let missing: Vec<_> = goods
        .into_iter()
        .chain(orbital)
        .filter(|k| items.id(k).is_none())
        .collect();
    assert!(missing.is_empty(), "default_items 缺少厂内料：{missing:?}");
}
