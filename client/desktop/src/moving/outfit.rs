//! 局内只给自己换装。离屏试衣允许把同款套在不同姿势的样板上。

use super::Moving;
use mw_play::VoxelGame;
use mw_scene::voxel::figure::{wardrobe::OutfitIdentity, FigureBook, Outfit, Style};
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
    /// 解析该人物最终穿戴的风格、自制造型与用于贴图查找的条目键（远端绝不借用本机 `self.id`）。
    pub fn worn(
        &self,
        book: &FigureBook,
        person: u64,
        remote: Option<OutfitIdentity<'_>>,
    ) -> (Style, Option<Arc<Outfit>>, Option<String>) {
        if person != 0 && !self.preview {
            let (style, outfit) = book.remote_outfit(remote);
            let tile_id = outfit.as_ref().and(remote).map(|r| r.id.to_owned());
            return (style, outfit, tile_id);
        }
        if let Some(item) = book.outfit(&self.id) {
            return (item.style, Some(item.clone()), Some(self.id.clone()));
        }
        let style = Style::ALL.into_iter().find(|s| s.key() == self.id);
        (style.unwrap_or_default(), None, None)
    }

    pub fn apply_pack_tiles(
        outfit_id: Option<&str>,
        game: &VoxelGame,
        draw: &mut mw_scene::voxel::figure::FigureDraw,
    ) {
        let Some(id) = outfit_id.filter(|_| draw.outfit.is_some()) else {
            return;
        };
        for (i, slot_name) in mw_scene::voxel::figure::TILE_NAMES.into_iter().enumerate() {
            let key = format!("player_pack:{id}:{slot_name}");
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
    /// 当前本机选中的造型条目键。
    pub(crate) fn current_outfit_id(&self) -> &str {
        &self.cast.choice.id
    }

    /// 清除指定远端人物的衣物关节运动历史。
    pub(crate) fn clear_remote_outfit_history(&mut self, id: u64) {
        if id != 0 {
            self.cast.dresser.clear_player(id);
        }
    }

    /// 和本机第三人称共用选择。无效或已移除的造型不会覆盖默认手臂。
    pub(crate) fn hand_outfit(&self, game: &VoxelGame) -> (&str, Style) {
        let choice = &self.cast.choice;
        let (style, outfit, _) = choice.worn(game.figure_book(), 0, None);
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
        assert_eq!(choice.worn(&book, 0, None).0, Style::Smith);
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
            let (style, item, tile_id) = choice.worn(&book, 0, None);
            assert_eq!(item.is_some(), book.outfit(id).is_some());
            assert_eq!(tile_id.as_deref(), item.is_some().then_some(id));
            if item.is_none() {
                assert_eq!(style.key(), id);
            }
            let (other, remote, remote_tile) = choice.worn(&book, 42, None);
            assert_eq!(other, Style::Smith);
            assert!(remote.is_none());
            assert!(remote_tile.is_none());
        }
        let mut pack_book = FigureBook::default();
        assert!(pack_book
            .add_pack_wardrobe(json, "field_kit", Some("1.0.0"))
            .is_empty());
        let local_choice = Choice {
            id: "dawnwing".into(),
            preview: false,
        };
        let peer_ok = OutfitIdentity {
            pack: "field_kit",
            id: "redleaf",
            version: "1.0.0",
        };
        let (_, matched, matched_tile) = local_choice.worn(&pack_book, 23, Some(peer_ok));
        assert!(matched.is_some());
        assert_eq!(matched_tile.as_deref(), Some("redleaf"));
        let peer_bad_ver = OutfitIdentity {
            version: "1.0.1",
            ..peer_ok
        };
        let (fallback, item, tile) = local_choice.worn(&pack_book, 23, Some(peer_bad_ver));
        assert_eq!(fallback, Style::Smith);
        assert!(item.is_none());
        assert!(tile.is_none());
    }
}
