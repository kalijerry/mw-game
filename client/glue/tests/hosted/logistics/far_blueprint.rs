//! 极远处的准星信息和蓝图框选与原点一样（#2476）。
use crate::{creative, world};
use mw_net_glue::Stepper;
use mw_play::build_tool::BuildCommand;
use mw_player::FrameInput;
use mw_world::{Coord, AIR};

/// 场地悬在半空，各处的地形不影响结果。
const HEIGHT: Coord = 200;
/// 奇数格：单精度在这么远一步是八千多格，凑整会偏到别处去。
const EDGE: Coord = 99_900_000_001;

fn build(b: &mut Stepper, command: BuildCommand) {
    b.game.request_build(command);
    b.frame(FrameInput::default());
}

/// 看一眼方块，框选两格复制，再到旁边粘贴。返回一路上看到的，格子都从场地原点量起。
fn look_copy_and_paste(b: &mut Stepper, x: Coord, z: Coord) -> Vec<String> {
    b.go([x, HEIGHT, z]).unwrap();
    let mut seen = Vec::new();
    b.set([-1, 0, -2], "base:dirt").unwrap();
    b.set([0, 0, -2], "base:stone").unwrap();
    b.notices.clear();
    // 准星指着石头朝南的那一面。
    b.aim([0.5, 0.5, -1.0]);
    let hit = b.target.expect("准星上有方块");
    assert_eq!(hit.cell.to_array(), [x, HEIGHT, z - 2]);
    let info = b.game.look_info(Some(hit), false).expect("有准星信息");
    seen.extend(info.lines.iter().cloned());

    b.hold("dirt", 1).unwrap();
    b.hold("stone", 1).unwrap();
    b.game.select_area(b.at(-1, 0, -2), b.at(0, 0, -2));
    build(b, BuildCommand::Copy);
    b.aim([-0.5, -0.02, 1.5]);
    build(b, BuildCommand::Paste);
    b.beats(20).unwrap();
    b.settle().unwrap();
    seen.append(&mut b.notices);
    for dx in -2..=2 {
        for dz in -2..=2 {
            let id = b.game.block(b.at(dx, 0, dz)).unwrap_or(AIR);
            seen.push(format!("{dx} {dz} {id:?}"));
        }
    }
    seen
}

#[test]
fn looking_and_blueprints_work_the_same_at_the_edge_of_the_world() {
    let mut w = world(101);
    let b = &mut w.bench;
    creative(b);
    let near = look_copy_and_paste(b, 0, 0);
    let count = |name: &str| {
        let id = format!("{:?}", b.block_id(name));
        near.iter().filter(|l| l.ends_with(&id)).count()
    };
    assert_eq!(
        (count("base:dirt"), count("base:stone")),
        (2, 2),
        "{near:?}"
    );
    for (x, z) in [(EDGE, -EDGE), (-EDGE, EDGE)] {
        assert_eq!(
            look_copy_and_paste(b, x, z),
            near,
            "左是 ({x}, {z})，右是原点"
        );
    }
}
