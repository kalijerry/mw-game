//! 右键机器：开窗、放料取货、复制配方、缺料清单。
use super::machine_kit::{aim_top, click, contents, order, place, window, CHOOSE, CONFIGURE, FUEL};
use crate::{creative, world};
use mw_play::{CellState, PlanSheet};
use mw_world::{BlockRegistry, AIR};

/// 手里拿着机器，对着已放下的机器右键：打开窗口，不是再放一个。
#[test]
fn right_clicking_a_machine_while_holding_one_opens_it_in_either_mode() {
    for survival in [true, false] {
        let mut w = world(7);
        let b = &mut w.bench;
        if !survival {
            creative(b);
        }
        let at = place(b, [1, 0, -1], "base:press");
        b.hold("press", 3).unwrap();
        aim_top(b, at);
        assert_eq!(click(b, false), Some(at), "生存={survival}：右键应打开窗口");
        b.sync(at).unwrap();
        assert_eq!(
            b.game.block(at.offset([0, 1, 0])),
            Some(AIR),
            "没有多放一台"
        );
        assert_eq!(b.count("press"), 3, "没有多放一台");
    }
}

/// 手持原料右键直接放进机器，空手潜行右键收成品，都不开窗口。
#[test]
fn right_click_feeds_a_machine_and_sneak_click_collects_without_a_window() {
    let mut w = world(7);
    let b = &mut w.bench;
    let at = place(b, [1, 0, -1], "base:press");
    let recipe = window(b, at).recipes.remove(0);
    let need = recipe.inputs[0].0.clone();
    // 冲压机里同样的料能做几种东西，先选好。
    order(b, at, CHOOSE, &format!("recipe:{}", recipe.id), 1);
    b.hold(&need, 5).unwrap();
    aim_top(b, at);
    assert_eq!(click(b, false), None, "放料时不开窗口");
    b.until("手里的料放进去了", |b| b.count(&need) == 0)
        .unwrap();

    // 接上发电机，让它真的压出成品。
    place(b, [2, 0, -1], "base:cable");
    let generator = place(b, [2, 0, 0], "base:generator");
    b.hold("coal", 1).unwrap();
    order(b, generator, FUEL, "coal", 1);
    b.beats(600).unwrap();
    let ready = window(b, at).outputs;
    assert!(ready.iter().map(|(_, n)| n).sum::<u32>() > 0, "应有成品");
    let before: Vec<u32> = ready.iter().map(|(k, _)| b.count(k)).collect();
    aim_top(b, at);
    assert_eq!(click(b, true), None);
    assert!(window(b, at).outputs.is_empty());
    for ((key, n), had) in ready.iter().zip(before) {
        b.until("成品进背包", |b| b.count(key) == had + n).unwrap();
    }
}

/// 流向扳手潜行右键复制配方，右键别的机器粘贴。
#[test]
fn the_flow_wrench_copies_a_recipe_choice_from_one_machine_to_the_next() {
    let mut w = world(7);
    let b = &mut w.bench;
    let at = place(b, [1, 0, -1], "base:press");
    let id = window(b, at).recipes[0].id;
    order(b, at, CHOOSE, &format!("recipe:{id}"), 1);
    b.hold("flow_tool", 1).unwrap();
    aim_top(b, at);
    click(b, true);
    order(b, at, CHOOSE, "recipe:auto", 1);
    order(b, at, CONFIGURE, "faces:0", 1);
    assert_eq!(window(b, at).choice, None);

    assert_eq!(click(b, false), None, "粘贴时不开窗口");
    assert_eq!(window(b, at).choice, Some(id));
}

/// 右键储能柜，服务端有内容可回。桌面端只把它画成信息卡。
#[test]
fn right_clicking_a_battery_asks_for_its_window() {
    let mut w = world(7);
    let b = &mut w.bench;
    let at = place(b, [1, 0, -1], "base:battery");
    b.aim([1.5, 0.99, -0.5]);
    assert_eq!(click(b, false), Some(at));
    assert!(mw_play::is_look_only(&contents(b, at)));
}

/// 没搭完的控制器空手右键列出缺料。
#[test]
fn an_unfinished_controller_opens_its_missing_list() {
    let mut w = world(7);
    let b = &mut w.bench;
    let at = place(b, [1, 0, -1], "base:kiln_ctrl");
    b.aim([1.5, 0.99, -0.5]);
    assert_eq!(click(b, false), Some(at));
    let data = contents(b, at);
    let id = |name: &str| b.game.registry().lookup(name);
    let plan = PlanSheet::decode(&data, id).expect("控制器被跟踪");
    assert!(plan.cells.contains(&(at, CellState::Present)));
    let missing = plan.cells.iter().filter(|c| c.1 != CellState::Present);
    assert_eq!(missing.count(), 16);
}

/// 右键分区开关：客户端先问窗口，服务端回的是只给信息卡的开关读数。
#[test]
fn a_zone_breaker_answers_with_its_state_for_the_info_card() {
    let mut w = world(7);
    let b = &mut w.bench;
    let at = place(b, [1, 0, -1], "base:zone_breaker");
    b.aim([1.5, 0.99, -0.5]);
    assert_eq!(click(b, false), Some(at));
    let data = contents(b, at);
    assert!(mw_play::is_look_only(&data));
    let card = mw_factory_host::SwitchCard::decode(&data).unwrap();
    assert!(card.breaker && !card.open);
}
