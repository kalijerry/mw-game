//! 世界里每帧都在动的东西交给渲染器：掉落物、生物、载具、玩家，和机器的立体造型。

mod cast;
mod creatures;
#[cfg(all(test, feature = "factory"))]
mod crowd_bench;
mod drops;
pub(crate) mod glow;
mod held_outline;
mod people;
pub use cast::Cast;
pub use people::People;
mod keep;
mod outfit;
pub(crate) mod stock;
mod warden;

use crate::particles::ParticleHost;
use glam::{DVec3, Vec3};
use mw_graphics::caps::Item;
use mw_graphics::Renderer;
use mw_items::ItemId;
use mw_play::VoxelGame;
use mw_scene::scene::Frame;
use mw_scene::voxel::actor_anim::{ActorAnim, Animator};
use mw_scene::voxel::actor_attack::Attacks;
use mw_scene::voxel::actors::ActorRenderInstance;
use mw_scene::voxel::figure::Gesture;
use mw_scene::voxel::parts::PartFrame;
use mw_scene::voxel::rig::crowd::Viewpoint;
use mw_scene::voxel::{actor_mesh, ChunkMesh};
use std::time::Instant;

#[cfg(any(target_os = "macos", all(windows, target_arch = "x86_64")))]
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
    /// 掉落物动画状态机、轮廓缓存与同帧姿态。
    drop_fx: drops::DropFx,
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
    /// 掉落物、别人手里、箭和身上火焰的照明。
    glow: glow::Glows,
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

    /// 在粒子上传前推进掉落物动画，并把本帧微尘/闪光提示与接触阴影写入 `particles`。
    pub(crate) fn step_drops(
        &mut self,
        game: &mut VoxelGame,
        particles: &mut ParticleHost,
        dt: f32,
        peer_chest: impl Fn(&VoxelGame, u64) -> Option<[f64; 3]>,
    ) {
        self.drop_fx.step(game, particles, dt, peer_chest);
    }

    /// 离屏摆拍放几个掉落物，见 [`drops::DropFx::stage`]。
    pub(crate) fn stage_drops(&mut self, inputs: &[mw_scene::voxel::drops::DropVisualInput]) {
        self.drop_fx.stage(inputs);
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
        self.light(gpu, game, actors, frame.eye);
        let debris = std::mem::take(&mut self.debris);
        let meshes = actor_mesh::merge_dynamic(std::mem::take(&mut self.meshes), debris);
        self.cast.dresser.set_budget(sight.drape_budget());
        self.cast.show(gpu, game, &self.people, dt, meshes);
        self.machines(gpu, game, frame);
    }

    /// 跨后端复用的移动实体步进：返回 `(dynamic, unseen)` 合并网格与可选的机器部件库/姿态帧。
    #[cfg(any(target_os = "macos", all(windows, target_arch = "x86_64")))]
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

    #[cfg(any(target_os = "macos", all(windows, target_arch = "x86_64")))]
    fn pose_machines(
        &mut self,
        game: &mut VoxelGame,
        frame: &Frame<'_>,
        frustum: mw_scene::voxel::Frustum,
    ) -> Option<(&[mw_scene::voxel::MeshPart], &PartFrame)> {
        let view = Viewpoint {
            eye: frame.eye,
            frustum,
        };
        let stands = game.rig_stands_seen(&view);
        if stands.is_empty() {
            return None;
        }
        let crowd = self.stock.get(game)?;
        crowd.pose(&stands, &view, &mut self.parts);
        Some((crowd.shapes(), &self.parts))
    }

    /// 掉落物：方块用真实贴图的小方块，其他物品按立体像素轮廓或回退薄片绘制。生物是盒子拼的模型，按 [`Animator`] 迈步和转头，
    /// 给出 `gpu` 时能合批的直接交过去。
    fn drops(
        &mut self,
        gpu: Option<&mut Renderer>,
        game: &mut VoxelGame,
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
        let meshes =
            actor_mesh::merge_dynamic(self.drop_fx.meshes(game, dt, self.revision), creatures);
        let meshes = actor_mesh::merge_dynamic(meshes, wardens);
        self.meshes = actor_mesh::merge_dynamic(meshes, game.vehicle_pieces(self.revision));
    }

    /// 收这一帧会动的光源。掉落物姿态要先在 [`Self::drops`] 里定下。
    fn light(
        &mut self,
        gpu: &mut Renderer,
        game: &VoxelGame,
        actors: &[ActorRenderInstance],
        eye: DVec3,
    ) {
        let on = gpu.quality_level(Item::HandLight).on();
        let Some((voxels, _)) = gpu.voxels() else {
            return;
        };
        // 关着或画法没有局部灯时不收。
        if !on {
            voxels.set_moving_lights(&[]);
            return;
        }
        let of_item = |item| {
            let block = game.bindings().block_of(item)?;
            glow::block_glow(game, block)
        };
        self.glow.begin(eye);
        self.glow
            .drops(self.drop_fx.poses(), |id| of_item(ItemId(id)));
        let people = &self.people;
        self.glow
            .people(&people.seen, &people.holding, &people.off_holding, |key| {
                of_item(game.items().id(key)?)
            });
        self.glow.arrows(actors);
        let vitals = game.vitals_view();
        if vitals.burning && !vitals.dead {
            let stance = game.stance();
            let up = stance.turn * Vec3::Y;
            self.glow.burning(stance.feet, up, game.flicker_ms());
        }
        voxels.set_moving_lights(self.glow.pick());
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
