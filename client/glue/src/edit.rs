//! 本地预测的方块改动换成会话命令。

use mw_net::{NetSession, PredictionId, SessionCmd};
use mw_play::RemoteClick;
use mw_world::Coord;

/// 提交预测的单格改动。带点击信息的放置在追踪里仍记预测落块格。
pub fn send_edit(
    session: &NetSession,
    pos: [Coord; 3],
    block: &str,
    click: Option<RemoteClick>,
) -> Option<PredictionId> {
    let cmd = edit_cmd(pos, block, click);
    let target = matches!(&cmd, SessionCmd::UseBlock { .. }).then(|| pos.map(|v| v as f64));
    session.send_seen(cmd, target)
}

/// `block` 是改完以后这一格的方块名；带 `click` 的放置由服务端选朝向。
pub fn edit_cmd(pos: [Coord; 3], block: &str, click: Option<RemoteClick>) -> SessionCmd {
    match click {
        // 挖掘带着点击信息表示按住了连锁键。
        Some(click) if block == "base:air" => SessionCmd::BreakChain { pos: click.pos },
        None if block == "base:air" => SessionCmd::BreakBlock { pos },
        // 带朝向的放置：服务端按被点的面和放置环境选楼梯、台阶、朝向方块的变体。
        Some(click) => SessionCmd::UseBlock {
            pos: click.pos,
            face: click.face,
            hand: click.hand,
            look: click.look,
        },
        None => SessionCmd::PlaceBlock {
            pos,
            block: block.to_owned(),
        },
    }
}
