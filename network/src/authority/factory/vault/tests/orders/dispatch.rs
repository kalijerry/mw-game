//! 调度控制器接进服务端：看见机器缺料就向库网下单，按程序停机和放开。

use super::rig::{at, Line, MACHINE};
use super::stick;
use mw_coord::Coord;

/// 控制器立在终端上方，线缆从它绕到粉碎机。
const BRAIN: [Coord; 3] = [3, 2, 1];
const CABLES: [[Coord; 3]; 3] = [[3, 2, 2], [3, 2, 3], [2, 2, 3]];

/// 装好线和程序。控制器只有顶上出信号、其余面听，这里不接线。
fn wired(body: &str) -> Line {
    let mut line = Line::new(stick);
    line.set(BRAIN, "base:dispatch_controller");
    for cable in CABLES {
        line.set(cable, "base:control_cable");
    }
    let industry = &mut line.host.state.industry;
    let [x, y, z] = MACHINE;
    industry
        .configure(at(BRAIN), &format!("ctl:name:{x},{y},{z}:粉碎机"))
        .unwrap();
    let program = format!("ctl:program:every(1, function()\n{body}\nend)\n");
    industry.configure(at(BRAIN), &program).unwrap();
    line
}

#[test]
fn it_orders_from_the_vault_up_to_the_target_once() {
    let mut line = wired(r#"restock("white;all;item=stick", 8)"#);
    line.put("plank", 16);
    line.run(80);
    assert_eq!(line.stored("stick"), 8, "补到 8 根");
    line.run(80);
    assert_eq!((line.stored("stick"), line.stored("plank")), (8, 12));
    let orders = line.orders();
    assert!(orders.len() <= 1, "做完的补单不堆着：{orders:?}");
}

#[test]
fn it_holds_a_machine_and_keeps_it_held_after_reopening() {
    let mut line = wired(r#"stop("粉碎机")"#);
    line.run(30);
    let diagnose = |line: &Line| {
        let shop = &line.host.state.industry.shop;
        format!("{:?}", shop.diagnose(at(MACHINE)))
    };
    assert_eq!(diagnose(&line), "Some(Switched)");
    line.reopen();
    line.run(30);
    assert_eq!(diagnose(&line), "Some(Switched)");
    line.host
        .state
        .industry
        .configure(at(BRAIN), "ctl:program:")
        .unwrap();
    line.run(30);
    assert_ne!(diagnose(&line), "Some(Switched)");
}

/// 粉碎机换成装配机，指定一条只缺木棍的配方：控制器照缺口向库网下单。
#[test]
fn it_orders_what_a_starved_machine_is_missing() {
    let mut line = wired(r#"feed("粉碎机")"#);
    line.set(MACHINE, "base:assembler");
    let stick = line.id("stick");
    let want = format!("what: Item({stick}), have: 0");
    let shop = &mut line.host.state.industry.shop;
    let starved = (0..40_000).any(|id| {
        shop.set_recipe_choice(at(MACHINE), Some(id)).is_ok() && {
            let found = format!("{:?}", shop.diagnose(at(MACHINE)));
            found.starts_with("Some(Missing") && found.matches(&want).count() == 1
        }
    });
    assert!(starved, "没有用木棍的装配配方");
    assert_eq!(line.stored("stick"), 0);
    line.put("plank", 16);
    line.run(100);
    assert!(line.stored("stick") >= 4, "缺料应该已经下单做出");
}
