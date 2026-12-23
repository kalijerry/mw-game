//! 向服务端发机器命令、斜杠指令，和查询机器、容器的内容。

use super::Headless;
use mw_net::PredictionId;
use mw_play::Tell;
use mw_world::Coord;

impl Headless {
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

    /// 向服务端要一次机器内容。
    pub fn query_machine(&mut self, pos: [Coord; 3]) {
        self.machine = None;
        self.session.query_machine(pos);
    }

    /// 向服务端要一次容器内容。
    pub fn query_chest(&mut self, pos: [Coord; 3]) {
        self.chest = None;
        self.chest_wait += 1;
        self.session.query_chest(pos);
    }
}
