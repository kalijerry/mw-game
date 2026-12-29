//! 世界里每帧都在动的东西交给渲染器：掉落物、生物、载具、玩家，和机器的立体造型。

mod creatures;
#[cfg(all(test, feature = "factory"))]
mod crowd_bench;
mod held_outline;
mod people;
pub use people::People;
mod keep;
mod outfit;
pub(crate) mod stock;
mod warden;

use mw_graphics::Renderer;
use mw_play::VoxelGame;
use mw_scene::scene::Frame;
use mw_scene::voxel::actor_anim::{ActorAnim, Animator};
use mw_scene::voxel::actor_attack::Attacks;
use mw_scene::voxel::actors::ActorRenderInstance;
use mw_scene::voxel::figure::{Dresser, FigureDraw, Gesture, GestureLayer, Person, Walkers};
use mw_scene::voxel::parts::PartFrame;
use mw_scene::voxel::rig::crowd::Viewpoint;
use mw_scene::voxel::{actor_mesh, drops, ChunkMesh};
use std::time::Instant;

/// 玩家的步子和拼网格。
#[derive(Default)]
pub struct Cast {
    walkers: Walkers,
    gestures: GestureLayer,
    choice: outfit::Choice,
    dresser: Dresser,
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

    fn build(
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
                let (style, outfit) = self.choice.worn(book, person.id);
                let mut draw = game.figure_draw(person, pose, style);
                draw.outfit = outfit;
                self.choice.apply_pack_tiles(game, &mut draw);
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

#[cfg(target_os = "macos")]
pub(crate) type HostMovingStep<'a> = (
    Vec<ChunkMesh>,
    Vec<ChunkMesh>,
    Option<(&'a [mw_scene::voxel::MeshPart], &'a PartFrame)>,
);

/// 一局里会动的东西。
#[derive(Default)]
pub struct Moving {
    /// 机器造型的形状库。游戏里在后台建，见 [`Moving::stocked`]。
    stock: stock::Stock,
    parts: PartFrame,
    revision: u64,
    /// 本帧的掉落物、生物和载具，等玩家拼好一起交。
    meshes: Vec<ChunkMesh>,
    /// 生物的步子和转头。
    animator: Animator,
    attacks: Attacks,
    /// 复用每帧动作缓冲。
    poses: Vec<ActorAnim>,
    /// 哪些生物要拼网格。
    keep: keep::Keep,
    /// 合批画的生物。
    creatures: creatures::Creatures,
    /// 首领守卫，单独的造型。
    warden: warden::Warden,
    /// 玩家。
    cast: Cast,
    /// 这一帧的玩家名单，[`Moving::draw`] 之前填。
    pub people: People,
    /// 这一帧爆炸掀飞的碎块，[`Moving::draw`] 之前填。
    pub debris: Vec<ChunkMesh>,
    last: Option<Instant>,
}

impl Moving {
    /// 用已经在后台建的形状库。没建好之前机器先不画。
    pub(crate) fn stocked(stock: stock::Stock) -> Self {
        Self {
            stock,
            ..Self::default()
        }
    }

    /// 每帧调用一次，没有东西时清空上一帧的。
    pub fn draw(
        &mut self,
        gpu: &mut Renderer,
        game: &mut VoxelGame,
        actors: &[ActorRenderInstance],
        frame: &Frame<'_>,
    ) {
        let now = Instant::now();
        let dt = self
            .last
            .replace(now)
            .map_or(0.0, |was| now.duration_since(was).as_secs_f32());
        let sight = keep::Sight::of(gpu, game, frame);
        self.drops(Some(gpu), game, actors, dt, frame.eye.to_array(), &sight);
        let debris = std::mem::take(&mut self.debris);
        let meshes = actor_mesh::merge_dynamic(std::mem::take(&mut self.meshes), debris);
        self.cast.dresser.set_budget(sight.drape_budget());
        self.cast.show(gpu, game, &self.people, dt, meshes);
        self.machines(gpu, game, frame);
    }

    /// 跨后端复用的移动实体步进：返回 `(dynamic, unseen)` 合并网格与可选的机器部件库/姿态帧。
    #[cfg(target_os = "macos")]
    pub(crate) fn step_for_host(
        &mut self,
        game: &mut VoxelGame,
        actors: &[ActorRenderInstance],
        frame: &Frame<'_>,
        frustum: mw_scene::voxel::Frustum,
    ) -> HostMovingStep<'_> {
        let now = Instant::now();
        let dt = self
            .last
            .replace(now)
            .map_or(0.0, |was| now.duration_since(was).as_secs_f32());
        // 这个后端只把动态网格画进主画面。
        let sight = keep::Sight::new(frame.eye, frustum, &game.monitors());
        self.drops(None, game, actors, dt, frame.eye.to_array(), &sight);
        let debris = std::mem::take(&mut self.debris);
        let others = actor_mesh::merge_dynamic(std::mem::take(&mut self.meshes), debris);
        self.cast.dresser.set_budget(sight.drape_budget());
        let (dynamic, unseen) = self.cast.build(game, &self.people, dt, others, true);
        let machines = self.pose_machines(game, frame, frustum);
        (dynamic, unseen, machines)
    }

    #[cfg(target_os = "macos")]
    fn pose_machines(
        &mut self,
        game: &mut VoxelGame,
        frame: &Frame<'_>,
        frustum: mw_scene::voxel::Frustum,
    ) -> Option<(&[mw_scene::voxel::MeshPart], &PartFrame)> {
        let crowd = self.stock.get(game)?;
        let view = Viewpoint {
            eye: frame.eye,
            frustum,
        };
        crowd.pose(&game.rig_stands_seen(&view), &view, &mut self.parts);
        Some((crowd.shapes(), &self.parts))
    }

    /// 掉落物：方块用真实贴图的小方块，其他物品是图标做的薄片。生物是盒子拼的模型，按 [`Animator`] 迈步和转头，
    /// 给出 `gpu` 时能合批的直接交过去。
    fn drops(
        &mut self,
        gpu: Option<&mut Renderer>,
        game: &VoxelGame,
        actors: &[ActorRenderInstance],
        dt: f32,
        eye: [f64; 3],
        sight: &keep::Sight,
    ) {
        self.revision += 1;
        // 画不到的也照常迈步：步子按挪动累计，断了再转回来腿和头会跳一下。
        self.animator
            .update_into(dt, actors, Some(eye), &mut self.poses);
        let actors = &*self.attacks.update(dt, actors, eye, &mut self.poses);
        let kept = self.keep.pick_indices(sight, actors);
        let (kept, wardens) =
            self.warden
                .show(game, actors, kept, &self.poses, dt, eye, self.revision);
        let monitors = game.monitors();
        let creatures = self.creatures.show_game(
            gpu,
            game,
            actors,
            kept,
            &self.poses,
            eye,
            &monitors,
            self.revision,
        );
        let meshes = actor_mesh::merge_dynamic(
            drops::drop_meshes(&game.drop_instances(), self.revision),
            creatures,
        );
        let meshes = actor_mesh::merge_dynamic(meshes, wardens);
        self.meshes = actor_mesh::merge_dynamic(meshes, game.vehicle_pieces(self.revision));
    }

    fn machines(&mut self, gpu: &mut Renderer, game: &mut VoxelGame, frame: &Frame<'_>) {
        let Some(crowd) = self.stock.get(game) else {
            return;
        };
        let view = Viewpoint {
            eye: frame.eye,
            frustum: gpu.frustum(frame),
        };
        crowd.pose(&game.rig_stands_seen(&view), &view, &mut self.parts);
        if let Some((voxels, device)) = gpu.voxels() {
            if !voxels.has_part_shapes() {
                voxels.set_part_shapes(device, crowd.shapes());
            }
            voxels.set_parts(device, &self.parts);
        }
    }
}

impl Moving {
    /// 只改变本机形象，不生成手持操作或联机动作。
    pub(crate) fn gesture(&mut self, clip: Option<Gesture>) {
        self.cast.gestures.select(clip);
    }
}
