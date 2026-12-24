//! 往服务端发命令。

use super::Headless;
use crate::session_cmd;
use mw_net::PredictionId;
use mw_play::{RemoteCmd, Tell};
use mw_world::Coord;

impl Headless {
    /// 发一条游戏层的命令。
    pub fn command(&mut self, cmd: RemoteCmd) -> Option<PredictionId> {
        self.command_seen(cmd, None)
    }

    /// 同 [`Self::command`]，`target` 是发出时本机看到的目标位置（操作追踪用）。
    pub fn command_seen(
        &mut self,
        cmd: RemoteCmd,
        target: Option<[f64; 3]>,
    ) -> Option<PredictionId> {
        let tell = cmd.tell();
        let key = self.session.send_seen(session_cmd(cmd), target)?;
        self.pending.insert(key, tell);
        Some(key)
    }

    /// 发一条机器命令（放入、取走、选配方、使用等）。
    pub fn factory(
        &mut self,
        pos: [Coord; 3],
        kind: u8,
        item: &str,
        count: u32,
    ) -> Option<PredictionId> {
        let key = self.session.send(mw_net::SessionCmd::Factory {
            pos,
            kind,
            item: item.to_owned(),
            count,
            expect_rev: 0,
        })?;
        self.pending.insert(key, Tell::Use);
        Some(key)
    }

    /// 发一行斜杠指令。
    pub fn server_command(&self, line: String) {
        self.session.send_server_command(line);
    }

    /// 让服务端给本局玩家留操作记录（调试器用）。
    pub fn share_op_records(&self) {
        self.auth.share_op_records(true);
    }

    /// 本局的操作记录，见 [`mw_net::optrace`]。
    pub fn ops(&self) -> &mw_net::optrace::OpLog {
        self.session.ops()
    }
}
