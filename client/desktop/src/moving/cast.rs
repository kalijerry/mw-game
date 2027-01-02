//! 玩家的步态推进与网格拼装，从 `moving` 拆出以保持文件精简。

use super::{held_outline, outfit, Moving, People};
use mw_graphics::Renderer;
use mw_play::VoxelGame;
use mw_scene::voxel::figure::{Dresser, FigureDraw, GestureLayer, Person, Walkers};
use mw_scene::voxel::{actor_mesh, drops, ChunkMesh};

/// 玩家的步子和拼网格。
#[derive(Default)]
pub struct Cast {
    walkers: Walkers,
    pub(super) gestures: GestureLayer,
    pub(super) choice: outfit::Choice,
    pub(super) dresser: Dresser,
    revision: u64,
    /// 手持物品的轮廓，和第一人称的手出自同一套模型。
    outline: held_outline::Outline,
}

impl Cast {
    /// 只有离屏摆拍才会给所有样板同时试穿。
    pub(crate) fn preview() -> Self {
        let mut cast = Self::default();
        cast.choice.preview = true;
        cast.outline.wait();
        cast
    }

    /// 离屏样板只上传最后一帧，预热不写显卡。
    pub(crate) fn preview_step(&mut self, game: &VoxelGame, people: &People, dt: f32) {
        self.build(game, people, dt, Vec::new(), false);
    }

    pub(super) fn build(
        &mut self,
        game: &VoxelGame,
        people: &People,
        dt: f32,
        others: Vec<ChunkMesh>,
        shadows: bool,
    ) -> (Vec<ChunkMesh>, Vec<ChunkMesh>) {
        self.revision += 1;
        let all: Vec<Person> = people.seen.iter().chain(&people.unseen).copied().collect();
        // 步态始终推进。没有画面需要第一人称全身时，跳过其网格。
        let count = if shadows {
            all.len()
        } else {
            people.seen.len()
        };
        // 第一人称的自己也在步态名单里，只投影子和进倒影。隐藏时清空，切回来不补播。
        let gesture = if people.seen.iter().any(|p| p.id == 0) {
            Some((0, &mut self.gestures))
        } else {
            self.gestures.clear();
            None
        };
        let poses = self.walkers.update_with_gesture(dt, &all, gesture);
        let book = game.figure_book();
        let mut draws: Vec<FigureDraw> = all
            .iter()
            .zip(poses)
            .take(count)
            .map(|(&person, pose)| {
                let remote = people.outfits.get(&person.id).map(|look| {
                    mw_scene::voxel::figure::wardrobe::OutfitIdentity {
                        pack: &look.pack,
                        id: &look.id,
                        version: &look.version,
                    }
                });
                let (style, outfit, tile_id) = self.choice.worn(book, person.id, remote);
                let mut draw = game.figure_draw(person, pose, style);
                draw.outfit = outfit;
                outfit::Choice::apply_pack_tiles(tile_id.as_deref(), game, &mut draw);
                draw
            })
            .collect();
        for draw in &mut draws {
            if matches!(draw.person.held, Some(drops::DropShape::Sprite { .. })) {
                let key = people.holding.get(&draw.person.id);
                draw.held_outline = key.map_or_else(Vec::new, |k| self.outline.of(k));
            }
            if matches!(draw.person.off, Some(drops::DropShape::Sprite { .. })) {
                let key = people.off_holding.get(&draw.person.id);
                draw.off_outline = key.map_or_else(Vec::new, |k| self.outline.of(k));
            }
        }
        let (seen, unseen) = self
            .dresser
            .meshes(&draws, people.seen.len(), self.revision, dt);
        (actor_mesh::merge_dynamic(others, seen), unseen)
    }

    /// 把玩家和 `others`（掉落物、生物等）一起交给渲染器。第一人称的自己另交，只投影子和进倒影。
    pub fn show(
        &mut self,
        gpu: &mut Renderer,
        game: &VoxelGame,
        people: &People,
        dt: f32,
        others: Vec<ChunkMesh>,
    ) {
        let (meshes, unseen) = self.build(game, people, dt, others, gpu.needs_unseen());
        if let Some((voxels, device)) = gpu.voxels() {
            voxels.set_dynamic(device, &meshes);
            voxels.set_unseen(device, &unseen);
        }
    }
}

impl Moving {
    /// 联机切换会话或维度时，旧玩家编号的动画历史必须立即释放。
    pub(crate) fn clear_remote_pose_history(&mut self) {
        self.cast.walkers.retain_player(0);
        self.cast.dresser.retain_player(0);
    }
}
