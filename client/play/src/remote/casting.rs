//! 联机的砂床：挖槽在本机改，浇铸和关窗时把整张砂床交给服务端；料和铸件由服务端办。
//! 开窗时经机器窗口查询取回服务端存的砂床和手艺簿。

use super::RemoteCmd;
use crate::game::VoxelGame;
use mw_casting::{bed_text, read_window};
use mw_world::{BlockPos, Coord};

impl VoxelGame {
    /// 返回这次右键是否开了砂床窗口。
    #[cfg(feature = "factory")]
    pub(crate) fn pick_remote_casting(&mut self, action: Option<mw_player::UseAction>) -> bool {
        let Some(mw_player::UseAction::Use(c)) = action else {
            return false;
        };
        let at = BlockPos::new(c.x, c.y, c.z);
        if !self.is_casting_bed(at) {
            return false;
        }
        let Some(edits) = self.remote_edits.as_mut() else {
            return false;
        };
        edits.sync.queries.push(c.to_array());
        self.utility.casting_touched = None;
        self.utility.casting = Some(at);
        true
    }

    /// 收下服务端回的砂床窗口；不是砂床窗口返回假，交给机器窗口处理。
    pub fn apply_remote_casting(&mut self, pos: [Coord; 3], data: &[u8]) -> bool {
        match read_window(data) {
            None => false,
            Some(Ok(beds)) => {
                if self.utility.casting_touched != Some(pos) {
                    self.dim.casting.set(pos, beds.get(pos));
                }
                self.dim.casting.learn_from(&beds);
                true
            }
            Some(Err(e)) => {
                eprintln!("服务端回的砂床读不出：{e}");
                true
            }
        }
    }

    /// 联机时把 `at` 的砂床交给服务端；`pour` 为真时接着浇一炉。单机时什么都不做。
    pub(crate) fn send_casting(&mut self, at: BlockPos, pour: bool) {
        if self.remote_edits.is_some() {
            let text = bed_text([at.x, at.y, at.z], &self.casting_bed(at));
            self.push_remote_use(RemoteCmd::Casting { text, pour });
            self.utility.casting_touched = None;
        }
    }

    /// 砂床是否由服务端结算。
    pub(crate) fn is_remote_casting(&self) -> bool {
        self.remote_edits.is_some()
    }

    /// 砂床窗口关上了。
    pub fn close_casting(&mut self, at: BlockPos) {
        if self.is_casting_bed(at) {
            self.send_casting(at, false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::casting::CastingEdit;
    use crate::remote::tests::remote;
    use mw_casting::{window, Bed, Beds};
    use mw_world::{BlockRegistry, Chunk, ChunkPos, LocalPos};

    #[test]
    fn a_late_reply_keeps_the_cells_dug_since_opening() {
        let mut game = remote();
        let mut chunk = Chunk::default();
        let id = game.registry.lookup(mw_sandbox::casting_bed::CASTING_BED);
        chunk.set(LocalPos::new(1, 2, 3), id.unwrap());
        game.apply_remote_chunk(ChunkPos::new(0, 0, 0), chunk);
        let at = BlockPos::new(1, 2, 3);
        assert!(game.edit_casting(at, CastingEdit::Tin(2)));
        let empty = window(&Beds::default(), [1, 2, 3]);
        assert!(game.apply_remote_casting([1, 2, 3], &empty));
        assert_eq!(game.casting_bed(at).tin, 2);
        // 交给服务端以后，回话重新算数。
        game.close_casting(at);
        assert!(game.apply_remote_casting([1, 2, 3], &empty));
        assert_eq!(game.casting_bed(at), Bed::default());
    }

    #[test]
    fn only_casting_bytes_are_taken_as_a_bed() {
        let mut game = remote();
        let mut bed = Bed::default();
        bed.tin = 3;
        let mut beds = Beds::default();
        beds.set([1, 2, 3], bed.clone());
        assert!(!game.apply_remote_casting([1, 2, 3], b"K"));
        assert!(game.apply_remote_casting([1, 2, 3], &window(&beds, [1, 2, 3])));
        assert_eq!(game.casting_bed(BlockPos::new(1, 2, 3)), bed);
    }
}
