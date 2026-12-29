//! 自动合成器的扳手复制粘贴与蓝图设置行读写。

use super::{fallback, Ask, QuickReply};
use crate::VoxelGame;
use mw_actions::base::recipe_memory;
use mw_items::RecipeRegistry;
use mw_mod_containers::crafter::CRAFTER_BLOCK;
use mw_mod_containers::Containers;
use mw_world::{BlockPos, BlockRegistry};

const PREFIX: &str = "crafter:";
const AUTO_TAG: &str = "crafter:auto:";
const PULSE_TAG: &str = "crafter:pulse:";

/// 编码一条蓝图或批量设置用的合成器配方行。
pub(crate) fn crafter_item(recipe_id: &str, pulse: bool) -> String {
    let prefix = if pulse { PULSE_TAG } else { AUTO_TAG };
    format!("{prefix}{recipe_id}")
}

/// 这些设置行是否属于自动合成器。
pub(crate) fn is_crafter_lines(lines: &[String]) -> bool {
    lines.iter().any(|l| l.starts_with(PREFIX))
}

/// 解析合成器设置行，返回 `(配方标识, 是否按信号做)`。
pub(crate) fn parse_crafter(line: &str) -> Option<(&str, bool)> {
    if let Some(id) = line.strip_prefix(PULSE_TAG) {
        (!id.is_empty()).then_some((id, true))
    } else if let Some(id) = line.strip_prefix(AUTO_TAG) {
        (!id.is_empty()).then_some((id, false))
    } else {
        None
    }
}

fn paste_op(recipes: &RecipeRegistry, recipe_id: &str, pulse: bool) -> Option<crate::ContainerOp> {
    let at = recipes
        .all()
        .iter()
        .position(|r| r.id == recipe_id && r.fits_grid(3))?;
    let flag = if pulse { recipe_memory::PASTE_PULSE } else { 0 };
    let number = u32::try_from(at + 1).ok()?;
    Some(crate::ContainerOp {
        kind: recipe_memory::PASTE,
        slot: 0,
        count: number | flag,
    })
}

fn empty_done(notes: Vec<String>) -> QuickReply {
    QuickReply::Done {
        cmds: Vec::new(),
        notes,
    }
}

fn decode_memory(
    game: &VoxelGame,
    pos: BlockPos,
    data: Option<&[u8]>,
) -> Option<mw_mod_containers::Memory> {
    let (_, raw) = crate::LockWindow::window(data?).ok()?;
    let items = game.chests().items().clone();
    let contents = Containers::decode(raw, items).ok()?;
    contents.get([pos.x, pos.y, pos.z])?.memory().cloned()
}

impl VoxelGame {
    /// `pos` 处的方块是不是自动合成器。
    pub(crate) fn is_crafter_at(&self, pos: BlockPos) -> bool {
        self.block(pos)
            .and_then(|id| self.registry.def(id))
            .is_some_and(|d| d.name == CRAFTER_BLOCK)
    }

    /// 服务端的容器内容到了（如合成器扳手复制粘贴或蓝图读写）。这一格记着快速操作就按内容执行。
    pub fn remote_quick_chest(&mut self, pos: BlockPos, data: Option<&[u8]>) -> QuickReply {
        let has = self
            .remote_edits
            .as_ref()
            .is_some_and(|e| e.sync.quick.contains_key(&pos));
        if !has {
            return QuickReply::Open;
        }
        let ask = self
            .remote_edits
            .as_mut()
            .and_then(|e| e.sync.quick.remove(&pos));
        let Some(ask) = ask else {
            return QuickReply::Open;
        };
        let memory = decode_memory(self, pos, data);
        match ask {
            Ask::Setup { lines, tries } => {
                if !self.is_crafter_at(pos) {
                    self.retry_setup(pos, lines, tries);
                    return empty_done(Vec::new());
                }
                let parsed = lines.iter().find_map(|l| parse_crafter(l));
                let op = parsed.and_then(|(id, pulse)| paste_op(self.recipes(), id, pulse));
                match op {
                    Some(op) => QuickReply::Container {
                        op,
                        notes: Vec::new(),
                    },
                    None => empty_done(Vec::new()),
                }
            }
            Ask::Read { index } => {
                if let Some(m) = memory {
                    self.record_setting(index, &[crafter_item(&m.recipe, m.pulse)]);
                }
                empty_done(Vec::new())
            }
            Ask::Copy => {
                let mut notes = Vec::new();
                match memory {
                    Some(m) => {
                        self.copied_crafter = Some((m.recipe, m.pulse));
                        self.copied_recipe = None;
                        notes.push(crate::i18n::tr("play.quick.copied"));
                    }
                    None => {
                        let had = self.copied_crafter.take().is_some()
                            | self.copied_recipe.take().is_some();
                        if had {
                            notes.push(crate::i18n::tr("play.quick.cleared"));
                        }
                    }
                }
                empty_done(notes)
            }
            Ask::Use {
                wrench: true,
                swept,
                ..
            } => {
                if let Some((id, pulse)) = self.copied_crafter.clone() {
                    match paste_op(self.recipes(), &id, pulse) {
                        Some(op) => QuickReply::Container {
                            op,
                            notes: vec![crate::i18n::tr("play.quick.pasted")],
                        },
                        None => empty_done(vec![crate::i18n::tr("play.quick.paste_refused")]),
                    }
                } else if self.copied_recipe.is_some() {
                    empty_done(vec![crate::i18n::tr("play.quick.paste_refused")])
                } else {
                    fallback(swept)
                }
            }
            Ask::Use { swept, .. } => fallback(swept),
            Ask::Take | Ask::Arrow { .. } => empty_done(Vec::new()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crafter_setting_round_trips_including_colons_in_recipe_id() {
        for pulse in [false, true] {
            let line = crafter_item("pack:custom:torch", pulse);
            assert!(is_crafter_lines(std::slice::from_ref(&line)));
            assert_eq!(parse_crafter(&line), Some(("pack:custom:torch", pulse)));
        }
        assert!(!is_crafter_lines(&["recipe:7".to_owned()]));
        assert_eq!(parse_crafter("crafter:auto:"), None);
        assert_eq!(parse_crafter("faces:5"), None);
    }
}
