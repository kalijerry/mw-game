//! 机器脚本共用：按桌面端的做法右键机器、发工厂命令、读机器窗口。
use mw_net_glue::Stepper;
use mw_play::{FrameOutput, MachineWindow, QuickReply, Survival};
use mw_player::FrameInput;
use mw_world::BlockPos;

/// 放入原料。
pub const INSERT: u8 = 0;
/// 加燃料。
pub const FUEL: u8 = 1;
/// 选配方。
pub const CHOOSE: u8 = 3;
/// 改各面进出。
pub const CONFIGURE: u8 = 6;

/// 走一帧并把画面结果交回来（[`Stepper::frame`] 会丢掉它）。服务端不推进。
pub fn frame(b: &mut Stepper, input: FrameInput) -> FrameOutput {
    b.net.receive(&mut b.game, &b.items, &mut b.inv);
    let mut survival = Survival {
        inv: &mut b.inv,
        items: &b.items,
        mode: b.mode,
    };
    let out = b.game.frame_with(&input, 0.05, &mut survival);
    b.net.send(&mut b.game, 0.05);
    out
}

/// 准星从上面对准机器的某一块顶面。机器按造型点选，整格的顶面上未必有东西。
pub fn aim_top(b: &mut Stepper, at: BlockPos) {
    let mut boxes = b.game.outline_groups([at.x, at.y, at.z]).concat();
    boxes.sort_by(|a, c| c.1[1].total_cmp(&a.1[1]));
    let origin = b.at(0, 0, 0);
    let cell = [at.x - origin.x, at.y - origin.y, at.z - origin.z].map(|v| v as f32);
    for (lo, hi) in boxes {
        b.aim([
            cell[0] + (lo[0] + hi[0]) / 2.,
            cell[1] + hi[1] - 0.001,
            cell[2] + (lo[2] + hi[2]) / 2.,
        ]);
        let hit = frame(b, FrameInput::default()).target;
        if hit.is_some_and(|h| h.cell.to_array() == [at.x, at.y, at.z] && h.normal.y == 1) {
            return;
        }
    }
    panic!("从这里点不到机器的顶面");
}

/// 朝准星点一下右键。窗口内容到了按快速操作处理；返回最后要开窗的那台。
pub fn click(b: &mut Stepper, sneak: bool) -> Option<BlockPos> {
    let mut input = FrameInput {
        use_pressed: true,
        use_held: true,
        ..Default::default()
    };
    input.movement.sneak = sneak;
    let out = frame(b, input);
    let mut window = None;
    if let Some(at) = out.opened {
        let data = b.machine(at).unwrap();
        match b.game.remote_quick(at, data.as_deref()) {
            QuickReply::Done { cmds, .. } => {
                for c in cmds {
                    order(b, at, c.kind, &c.item, c.count);
                }
            }
            QuickReply::Open => window = Some(at),
            QuickReply::Container { .. } => {}
        }
    }
    b.settle().unwrap();
    b.beats(2).unwrap();
    window
}

/// 发一条工厂命令并确认服务端执行了。
pub fn order(b: &mut Stepper, at: BlockPos, kind: u8, item: &str, count: u32) {
    let key = b.net.factory([at.x, at.y, at.z], kind, item, count);
    let key = key.expect("命令没有发出");
    b.settle().unwrap();
    assert_eq!(b.net.outcomes.remove(&key), Some(Ok(())), "{kind} {item}");
}

/// 服务端此刻回给 `at` 的窗口内容。
pub fn contents(b: &mut Stepper, at: BlockPos) -> Vec<u8> {
    let data = b.machine(at).unwrap().expect("那里应有窗口内容");
    let (_, inner) = mw_play::LockWindow::window(&data).unwrap();
    inner.to_vec()
}

/// 服务端此刻记着的机器。
pub fn window(b: &mut Stepper, at: BlockPos) -> MachineWindow {
    MachineWindow::decode(&contents(b, at)).unwrap()
}

/// 放一台方块，等服务端的工厂线认下它。
pub fn place(b: &mut Stepper, rel: [i32; 3], block: &str) -> BlockPos {
    b.set(rel, block).unwrap();
    b.beats(2).unwrap();
    b.at(rel[0], rel[1], rel[2])
}
