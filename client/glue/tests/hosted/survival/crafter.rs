//! 自动合成器：记下配方后，漏斗按配方分料，料齐就做；改成按信号做后，拉杆每接通一次做一份。
use crate::kit::{fill, held, run_ms};
use crate::world;
use mw_net_glue::Stepper;
use mw_play::{recipe_memory, Action, ContainerOp};
use mw_world::BlockPos;

fn tell(b: &mut Stepper, at: BlockPos, kind: u8, count: u32) -> Result<(), String> {
    b.act(Action::Container {
        pos: [at.x, at.y, at.z],
        op: ContainerOp {
            kind,
            slot: 0,
            count,
        },
    })
}

/// 配方指令里的序号：做 `item` 的第一条能在合成器里做的配方。
fn number_of(b: &Stepper, item: &str) -> u32 {
    let id = b.items.id(item).unwrap();
    let recipes = b.game.recipes().all();
    let at = recipes
        .iter()
        .position(|r| r.output.item == id && r.fits_grid(3))
        .unwrap();
    at as u32 + 1
}

#[test]
fn a_remembered_recipe_sorts_mixed_supplies_and_keeps_making() {
    let mut w = world(7);
    let b = &mut w.bench;
    // 先放容器、选配方、装料，再搭漏斗：视线被挡住的容器服务端不让碰。
    b.set([2, 5, 0], "base:chest").unwrap();
    b.set([2, 3, 0], "base:crafter").unwrap();
    let (input, crafter, output) = (b.at(2, 5, 0), b.at(2, 3, 0), b.at(2, 1, 0));
    let torch = number_of(b, "torch");
    tell(b, crafter, recipe_memory::SET, torch).unwrap();
    // 一种料在前面摆满好几格，另一种也进得去。
    fill(b, input, "coal", 6);
    fill(b, input, "stick", 6);
    fill(b, input, "dirt", 2);
    b.set([2, 1, 0], "base:chest").unwrap();
    b.set([2, 2, 0], "base:hopper_floor").unwrap();
    b.set([2, 4, 0], "base:hopper_floor").unwrap();
    run_ms(b, 16_000);
    assert_eq!(held(b, output, "torch"), 24, "六份料全做完");
    assert_eq!(held(b, crafter, "coal") + held(b, crafter, "stick"), 0);
    assert_eq!(held(b, input, "dirt"), 2, "用不上的料不收");

    // 换做法：按信号做。
    tell(b, crafter, recipe_memory::PULSE, 1).unwrap();
    b.set([2, 4, 0], "base:air").unwrap();
    b.set([2, 2, 0], "base:air").unwrap();
    fill(b, input, "coal", 2);
    fill(b, input, "stick", 2);
    b.set([2, 2, 0], "base:hopper_floor").unwrap();
    b.set([2, 4, 0], "base:hopper_floor").unwrap();
    run_ms(b, 6_000);
    assert_eq!(held(b, crafter, "coal"), 2, "料进格等着");
    assert_eq!(held(b, output, "torch"), 24, "没有信号不做");
    // 拉杆要有东西垫着，不然会掉下来。
    b.set([3, 2, 0], "base:stone").unwrap();
    for made in [28, 32] {
        b.set([3, 3, 0], "base:lever_on").unwrap();
        run_ms(b, 4_000);
        assert_eq!(held(b, output, "torch"), made, "一直接通只做一份");
        b.set([3, 3, 0], "base:lever").unwrap();
        run_ms(b, 500);
    }

    // 清掉以后什么都不再收。
    tell(b, crafter, recipe_memory::SET, 0).unwrap();
    b.set([2, 4, 0], "base:air").unwrap();
    fill(b, input, "coal", 1);
    b.set([2, 4, 0], "base:hopper_floor").unwrap();
    run_ms(b, 3_000);
    assert_eq!(held(b, crafter, "coal"), 0);

    // 复制来的配方连做法一起套上。
    let paste = torch | recipe_memory::PASTE_PULSE;
    tell(b, crafter, recipe_memory::PASTE, paste).unwrap();
    b.set([3, 3, 0], "base:air").unwrap();
    run_ms(b, 3_000);
    assert_eq!(held(b, crafter, "coal"), 1, "套上后重新收料");
    assert_eq!(held(b, output, "torch"), 32, "按信号做，没信号不动");
}
