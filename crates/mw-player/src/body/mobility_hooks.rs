//! 身体移动所需的特色方块探测：弹性落地、蜂蜜贴墙/低跳、蛛网与气泡柱。

use crate::cell::cell_at;
use crate::collide::Aabb;
use crate::mobility::{BounceKind, BubbleColumn, DragZone};
use crate::voxel::{Medium, Surface, VoxelView};
use glam::DVec3;

/// 贴着蜂蜜块侧壁下滑时的最大下落速度（格每秒）。
pub(super) const HONEY_SLIDE_SPEED: f32 = 2.2;

pub(super) fn touching_honey<V: VoxelView + ?Sized>(v: &V, pos: DVec3, radius: f32) -> bool {
    let reach = f64::from(radius + 0.06);
    for dy in [0.2, 1.0] {
        for (dx, dz) in [(reach, 0.0), (-reach, 0.0), (0.0, reach), (0.0, -reach)] {
            if v.surface(cell_at(pos + DVec3::new(dx, dy, dz))) == Surface::Honey {
                return true;
            }
        }
    }
    false
}

pub(super) fn on_honey<V: VoxelView + ?Sized>(v: &V, pos: DVec3, radius: f32) -> bool {
    let r = f64::from(radius) * 0.95;
    [(0.0, 0.0), (r, r), (r, -r), (-r, r), (-r, -r)]
        .into_iter()
        .any(|(dx, dz)| {
            let under = cell_at(pos + DVec3::new(dx, -0.05, dz));
            v.medium(under) == Medium::Solid && v.surface(under) == Surface::Honey
        })
}

pub(super) fn bounce_under<V: VoxelView + ?Sized>(
    v: &V,
    pos: DVec3,
    radius: f32,
) -> Option<BounceKind> {
    let r = f64::from(radius) * 0.95;
    for (dx, dz) in [(0.0, 0.0), (r, r), (r, -r), (-r, r), (-r, -r)] {
        let under = cell_at(pos + DVec3::new(dx, -0.05, dz));
        if v.medium(under) != Medium::Solid {
            continue;
        }
        match v.surface(under) {
            Surface::Slime => return Some(BounceKind::Slime),
            Surface::BounceFungusSmall => return Some(BounceKind::FungusSmall),
            Surface::BounceFungusLarge => return Some(BounceKind::FungusLarge),
            _ => {}
        }
    }
    None
}

pub(super) fn in_cobweb<V: VoxelView + ?Sized>(v: &V, body: &Aabb) -> bool {
    let mid = (body.min + body.max) * 0.5;
    [body.min.y + 0.1, mid.y, body.max.y - 0.1]
        .into_iter()
        .any(|y| v.drag_zone(cell_at(DVec3::new(mid.x, y, mid.z))) == DragZone::Cobweb)
}

pub(super) fn bubble_at<V: VoxelView + ?Sized>(v: &V, body: &Aabb) -> BubbleColumn {
    let mid = (body.min + body.max) * 0.5;
    for y in [body.min.y + 0.1, mid.y, body.max.y - 0.1] {
        let col = v.bubble_column(cell_at(DVec3::new(mid.x, y, mid.z)));
        if col != BubbleColumn::None {
            return col;
        }
    }
    BubbleColumn::None
}
