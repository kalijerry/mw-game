//! 局内只给自己换装。离屏试衣允许把同款套在不同姿势的样板上。

use super::Moving;
use mw_play::VoxelGame;
use mw_scene::voxel::figure::{FigureBook, Outfit, Style};
use std::sync::Arc;

pub(super) struct Choice {
    id: String,
    pub preview: bool,
}

impl Default for Choice {
    fn default() -> Self {
        let id = std::env::var("MW_FIGURE")
            .ok()
            .or_else(crate::storage::load_outfit)
            .unwrap_or_default();
        Self { id, preview: false }
    }
}

impl Choice {
    pub fn worn(&self, book: &FigureBook, person: u64) -> (Style, Option<Arc<Outfit>>) {
        if person != 0 && !self.preview {
            return (Style::default(), None);
        }
        if let Some(item) = book.outfit(&self.id) {
            return (item.style, Some(item.clone()));
        }
        let style = Style::ALL.into_iter().find(|s| s.key() == self.id);
        (style.unwrap_or_default(), None)
    }

    pub fn apply_pack_tiles(
        &self,
        game: &VoxelGame,
        draw: &mut mw_scene::voxel::figure::FigureDraw,
    ) {
        if (draw.person.id != 0 && !self.preview) || draw.outfit.is_none() {
            return;
        }
        for (i, slot_name) in mw_scene::voxel::figure::TILE_NAMES.into_iter().enumerate() {
            let key = format!("player_pack:{}:{slot_name}", self.id);
            let slot = game.icon_slot(&key);
            if slot != 0 {
                draw.tiles[i] = slot;
            }
        }
    }

    fn cycle(&mut self, book: &FigureBook) -> (String, String) {
        // 只在按键时拼一次列表，让内置项与当前包的标识使用同一借用范围。
        let mut ids: Vec<&str> = Vec::new();
        for style in Style::ALL {
            ids.push(style.key());
        }
        ids.extend(book.outfits().map(|(id, _)| id));
        let current = ids.iter().position(|&id| id == self.id).unwrap_or(0);
        let next = ids[(current + 1) % ids.len()];
        self.id = next.into();
        let name = match book.outfit(next) {
            Some(item) => item.name.clone(),
            None => mw_ui::i18n::tr(&format!("desk.outfit.{next}")),
        };
        (self.id.clone(), name)
    }
}

impl Moving {
    /// 和本机第三人称共用选择。无效或已移除的造型不会覆盖默认手臂。
    pub(crate) fn hand_outfit(&self, game: &VoxelGame) -> (&str, Style) {
        let choice = &self.cast.choice;
        let (style, outfit) = choice.worn(game.figure_book(), 0);
        let id = if outfit.is_some() {
            choice.id.as_str()
        } else {
            ""
        };
        (id, style)
    }

    /// 循环切换本机形象，返回供本地偏好保存的标识和通知里显示的名称。
    pub(crate) fn cycle_outfit(&mut self, game: &VoxelGame) -> (String, String) {
        self.cast.choice.cycle(game.figure_book())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_outfit_falls_back_and_switches_never_restyle_peers() {
        let mut book = FigureBook::default();
        let json = include_str!("../../../../assets/packs/default/models/wardrobe.json");
        assert!(book.add_wardrobe(json).is_empty());
        let mut choice = Choice {
            id: "gone".into(),
            preview: false,
        };
        assert_eq!(choice.worn(&book, 0).0, Style::Smith);
        for id in ["dawnwing", "redleaf", "seedbell", "skypost", "tidewick"] {
            assert!(book.outfit(id).is_some(), "未载入预设 {id}");
        }
        // 从失效的选择起步，走完内置造型和整份衣橱后再回到默认造型。
        let outfits = book.outfits().map(|(id, _)| id);
        for id in ["ranger", "suit"]
            .into_iter()
            .chain(outfits)
            .chain(["smith"])
        {
            assert_eq!(choice.cycle(&book).0, id);
            let (style, item) = choice.worn(&book, 0);
            assert_eq!(item.is_some(), book.outfit(id).is_some());
            if item.is_none() {
                assert_eq!(style.key(), id);
            }
            let (other, remote) = choice.worn(&book, 42);
            assert_eq!(other, Style::Smith);
            assert!(remote.is_none());
        }
    }
}
