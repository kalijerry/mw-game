//! 桌面端掉落物动画驱动、原始 3D 轮廓缓存与接触阴影/粒子提示收集。
//!
//! 轮廓缓存直接向 [`Shelf`] 读取原始 `thing.quads`（跳过手持的 `0.62` 缩放），
//! 按包围盒居中归一化后以 `item_id` 缓存；跳过 `u32::MAX` 与非 `base:` 命名空间物品。

use super::glow::block_glow;
use crate::hand::shelf::Shelf;
use crate::particles::ParticleHost;
use glam::Vec3;
use mw_items::ItemId;
use mw_play::VoxelGame;
use mw_scene::voxel::drops::{self, DropAnimator, DropPose, DropShape, DropVisualInput};
use mw_scene::voxel::held::Quad;
use mw_scene::voxel::particles::{drop_contact_shadow, Particle};
use mw_scene::voxel::ChunkMesh;
use std::collections::BTreeMap;

/// 掉落物最小可见阴影不透明度阈值。
const MIN_SHADOW_ALPHA: f32 = 1e-3;
/// 玩家胸口相对脚底的高度偏移（格，与 `figure_look` 一致）。
const CHEST_HEIGHT: f32 = 1.2;

/// 掉落物动画状态机、本帧待绘制姿态与 3D 立体像素轮廓缓存。
#[derive(Default)]
pub(super) struct DropFx {
    animator: DropAnimator,
    assets: Option<Shelf>,
    outlines: BTreeMap<u32, Vec<Quad>>,
    poses: Vec<DropPose>,
    prepared: bool,
}

impl DropFx {
    /// 推进一帧掉落物动画，并将产出的粒子提示与贴地接触阴影同帧写入 [`ParticleHost`]。
    pub(super) fn step(
        &mut self,
        game: &mut VoxelGame,
        particles: &mut ParticleHost,
        dt: f32,
        peer_chest: impl Fn(&VoxelGame, u64) -> Option<[f64; 3]>,
    ) {
        let inputs = game.drop_visual_inputs();
        let events = game.take_drop_visual_events();
        let game_ref: &VoxelGame = game;
        let out = self.animator.step(&inputs, &events, dt, |id, is_local| {
            if is_local {
                Some(local_chest(game_ref))
            } else {
                peer_chest(game_ref, id)
            }
        });
        particles.emit_drop_cues(&out.cues);
        particles.set_drop_shadows(collect_shadows(&out.poses));
        self.poses = out.poses;
        self.prepared = true;
    }

    /// 取本帧掉落物网格；若前置未调用 [`Self::step`]（如离屏摆拍），则原地补步一次。
    pub(super) fn meshes(
        &mut self,
        game: &mut VoxelGame,
        dt: f32,
        revision: u64,
    ) -> Vec<ChunkMesh> {
        let mut poses = if self.prepared {
            self.prepared = false;
            std::mem::take(&mut self.poses)
        } else {
            let inputs = game.drop_visual_inputs();
            let events = game.take_drop_visual_events();
            let game_ref: &VoxelGame = game;
            self.animator
                .step(&inputs, &events, dt, |_, is_local| {
                    is_local.then(|| local_chest(game_ref))
                })
                .poses
        };
        // 发光的东西自己不能是黑的：和拿在手里时一样按它的发光强度打亮。
        for pose in &mut poses {
            let block = game.bindings().block_of(ItemId(pose.item_id));
            if let Some((level, _)) = block.and_then(|b| block_glow(game, b)) {
                pose.block_light = pose.block_light.max(level * 17);
            }
        }
        self.warm_outlines(game, &poses);
        // 留着给照明用，光心跟画出来的位置走。
        self.poses = poses;
        let outlines = &self.outlines;
        drops::drop_pose_meshes(&self.poses, revision, |item_id| {
            outlines
                .get(&item_id)
                .map(Vec::as_slice)
                .filter(|q| !q.is_empty())
        })
    }

    /// 离屏摆拍：下一次 [`Self::meshes`] 画这批掉落物。等材质包读完，薄片物品才有轮廓。
    pub(super) fn stage(&mut self, inputs: &[DropVisualInput]) {
        self.assets.get_or_insert_with(Shelf::open).wait();
        self.poses = self.animator.step(inputs, &[], 1., |_, _| None).poses;
        self.prepared = true;
    }

    /// 本帧画出来的掉落物姿态，[`Self::meshes`] 之后有效。
    pub(super) fn poses(&self) -> &[DropPose] {
        &self.poses
    }

    fn warm_outlines(&mut self, game: &VoxelGame, poses: &[DropPose]) {
        let has_uncached_sprite = poses.iter().any(|p| {
            matches!(p.shape, DropShape::Sprite { .. })
                && p.item_id != u32::MAX
                && !self.outlines.contains_key(&p.item_id)
        });
        if !has_uncached_sprite {
            return;
        }
        // 材质包未读完时不缓存空结果，待后台读取完成后再补建。
        let shelf = self.assets.get_or_insert_with(Shelf::open);
        if !shelf.done() {
            return;
        }
        for pose in poses {
            if !matches!(pose.shape, DropShape::Sprite { .. }) || pose.item_id == u32::MAX {
                continue;
            }
            if self.outlines.contains_key(&pose.item_id) {
                continue;
            }
            let quads = game
                .item_key(pose.item_id)
                .and_then(base_short_key)
                .and_then(|short| shelf.get()?.item(short, short))
                .map(|thing| normalize_sprite_quads(thing.quads))
                .unwrap_or_default();
            self.outlines.insert(pose.item_id, quads);
        }
    }
}

fn local_chest(game: &VoxelGame) -> [f64; 3] {
    let stance = game.stance();
    (stance.feet + (stance.turn * Vec3::Y * CHEST_HEIGHT).as_dvec3()).to_array()
}

/// 仅放行 `base:` 命名空间与无冒号基础物品键，跳过其他命名空间或空键。
fn base_short_key(key: &str) -> Option<&str> {
    if let Some(short) = key.strip_prefix("base:") {
        (!short.is_empty()).then_some(short)
    } else if !key.contains(':') && !key.is_empty() {
        Some(key)
    } else {
        None
    }
}

/// 去除握点偏移并水平居中、底面落零，不叠加手持缩率。
fn normalize_sprite_quads(mut quads: Vec<Quad>) -> Vec<Quad> {
    if quads.is_empty() {
        return quads;
    }
    let (lo, hi) = quads
        .iter()
        .flat_map(|q| q.pos)
        .map(Vec3::from)
        .fold((Vec3::MAX, Vec3::MIN), |(a, b), p| (a.min(p), b.max(p)));
    let middle = Vec3::new((lo.x + hi.x) * 0.5, lo.y, (lo.z + hi.z) * 0.5);
    for p in quads.iter_mut().flat_map(|q| &mut q.pos) {
        p[0] -= middle.x;
        p[1] -= middle.y;
        p[2] -= middle.z;
    }
    quads
}

fn collect_shadows(poses: &[DropPose]) -> Vec<Particle> {
    let mut shadows = Vec::with_capacity(poses.len());
    for pose in poses {
        if pose.shadow_alpha <= MIN_SHADOW_ALPHA {
            continue;
        }
        let radius = shadow_radius(pose);
        if radius <= MIN_SHADOW_ALPHA {
            continue;
        }
        // 掉落物姿态光照为 0..=255，接触阴影参数要求 0..=15。
        shadows.push(drop_contact_shadow(
            pose.pos,
            pose.ground_y,
            radius,
            pose.shadow_alpha,
            pose.block_light / 17,
            pose.sky_light / 17,
        ));
    }
    shadows
}

fn shadow_radius(pose: &DropPose) -> f32 {
    let base = match pose.shape {
        DropShape::Cube { .. } => drops::CUBE_SIZE * 0.9,
        DropShape::Sprite { .. } | DropShape::Gear { .. } => drops::SPRITE_SIZE * 0.56,
    };
    let pile = 1.0 + 0.08 * f32::from(pose.copies.clamp(1, 5) - 1);
    let horiz = pose.scale[0].max(pose.scale[2]).max(0.0);
    base * pile * horiz
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Quat;
    use mw_scene::voxel::held::{slab, Grip};

    #[test]
    fn base_short_key_allows_base_and_skips_other_namespaces() {
        assert_eq!(base_short_key("base:apple"), Some("apple"));
        assert_eq!(base_short_key("apple"), Some("apple"));
        assert_eq!(base_short_key("base:"), None);
        assert_eq!(base_short_key("other:apple"), None);
        assert_eq!(base_short_key(""), None);
    }

    #[test]
    fn normalize_centers_xz_grounds_y_and_preserves_full_slab_size() {
        let px: Vec<u8> = [255u8, 120, 60, 255].repeat(4);
        let raw = slab(&px, 2, 2, Grip::Base);
        let norm = normalize_sprite_quads(raw);
        let (lo, hi) = norm
            .iter()
            .flat_map(|q| q.pos)
            .map(Vec3::from)
            .fold((Vec3::MAX, Vec3::MIN), |(a, b), p| (a.min(p), b.max(p)));
        assert!(((lo.x + hi.x) * 0.5).abs() < 1e-5);
        assert!(((lo.z + hi.z) * 0.5).abs() < 1e-5);
        assert!(lo.y.abs() < 1e-5);
        assert!(
            (hi.y - drops::SPRITE_SIZE).abs() < 1e-5,
            "must not apply CARRIED=0.62 shrink, got hi.y={}",
            hi.y
        );
    }

    #[test]
    fn collect_shadows_scales_light_to_15_and_skips_faded_poses() {
        let base = DropPose {
            id: 1,
            pos: [1.5, 5.2, 2.5],
            lift: 0.1,
            rot: Quat::IDENTITY,
            scale: [1.2, 0.8, 1.2],
            ground_y: 5.0,
            shadow_alpha: 0.45,
            shape: DropShape::Sprite { tile: 3 },
            copies: 3,
            item_id: 9,
            block_light: 170,
            sky_light: 255,
            seed: 42,
        };
        let faded = DropPose {
            shadow_alpha: 0.0,
            ..base
        };
        let shadows = collect_shadows(&[base, faded]);
        assert_eq!(shadows.len(), 1);
        assert_eq!((shadows[0].block_light, shadows[0].sky_light), (10, 15));
        assert!((shadows[0].pos[1] - 5.012).abs() < 1e-12);
        assert!(shadows[0].size > drops::SPRITE_SIZE * 0.56);
    }
}
