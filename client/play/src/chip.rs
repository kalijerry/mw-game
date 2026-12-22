//! 右键芯片：选好框就把框里的电路装进去；否则对着装好的芯片是拷贝，对着空白芯片是粘贴。
//!
//! 这里只决定这一下是什么意思，装配规则在 `mw_circuit::Site::fill`。

use crate::game::VoxelGame;
use crate::i18n::tr;
use mw_circuit::{Cell, ChipSource, Piece, SheetError};
use mw_world::{BlockAccess, BlockPos};
use mw_worldgen::dimension::DimensionId;

/// 上一片拷贝过的芯片：在哪个维度、哪一格。
#[derive(Default)]
pub(crate) struct ChipClip(Option<(DimensionId, Cell)>);

/// 右键一片芯片的意思。
enum Click {
    /// 装进这份内容。
    Fill(ChipSource),
    /// 记住这一片。
    Remember,
    /// 空白芯片，手上又没有可装的。
    Hint,
}

/// 装不成时给玩家看的话。
fn reason(e: &SheetError) -> String {
    let key = match e {
        SheetError::TooBig => "too_big",
        SheetError::NoPins => "no_pins",
        SheetError::TwoPins(_) => "two_pins",
        SheetError::ThinPin(_) => "thin_pin",
        SheetError::Nested(_) => "nested",
        SheetError::NoSource => "no_source",
        SheetError::NotChip | SheetError::Bad(_) => "failed",
    };
    tr(&format!("play.chip.{key}"))
}

impl VoxelGame {
    /// 右键 `at`：是芯片就处理并返回真。
    pub(crate) fn use_chip(&mut self, at: BlockPos, notes: &mut Vec<String>) -> bool {
        let block = self.dim.streamer.world().block(at);
        let piece = block.and_then(|id| self.dim.circuit.piece(id));
        if !matches!(piece, Some(Piece::Chip { .. })) {
            return false;
        }
        let cell = [at.x, at.y, at.z];
        let set = self.dim.circuit.site_mut().sheet(cell).is_some();
        match self.chip_click(set) {
            Click::Remember => {
                self.chip_clip.0 = Some((self.active_dimension().clone(), cell));
                notes.push(tr("play.chip.copied"));
            }
            Click::Hint => notes.push(tr("play.chip.hint")),
            Click::Fill(from) => {
                let done = self.dim.circuit.site_mut().fill(cell, from);
                notes.push(match (done, from) {
                    (Err(e), _) => reason(&e),
                    (Ok(_), ChipSource::Area(..)) => tr("play.chip.packed"),
                    (Ok(_), ChipSource::Copy(_)) => tr("play.chip.pasted"),
                });
            }
        }
        true
    }

    fn chip_click(&mut self, set: bool) -> Click {
        let c = |p: BlockPos| [p.x, p.y, p.z];
        if let Some((a, b)) = self.take_selection() {
            return Click::Fill(ChipSource::Area(c(a), c(b)));
        }
        if set {
            return Click::Remember;
        }
        match &self.chip_clip.0 {
            Some((dim, from)) if dim == self.active_dimension() => {
                Click::Fill(ChipSource::Copy(*from))
            }
            _ => Click::Hint,
        }
    }
}
