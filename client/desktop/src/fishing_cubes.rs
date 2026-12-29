//! 桌面端钓鱼浮漂与垂弧钓线绘制：单机与联机统一读取 `VoxelGame::bobbers()`。
//! 自己抛出的线连向本机持竿手位，其他玩家的线连向其插值后的杆尖位置。

use crate::voxel_app::players::Peers;
use mw_play::{BobberView, FrameOutput, VoxelGame};
use mw_scene::scene::Cube;

const BOBBER_RED: u32 = 0xd93829;
const BOBBER_WHITE: u32 = 0xf2f0e6;
const BOBBER_PIN: u32 = 0x2f343a;
const LINE_COLOR: u32 = 0x20262b;
const LINE_SEGMENTS: usize = 10;

/// 生成当前所有可见浮漂与钓线的 `Cube` 列表。
pub(crate) fn fishing_cubes(game: &VoxelGame, peers: &Peers, out: &FrameOutput) -> Vec<Cube> {
    let bobbers = game.bobbers();
    if bobbers.is_empty() {
        return Vec::new();
    }
    let now_ms = game.global_time_ms();
    let self_tip = own_rod_tip(out);
    let mut cubes = Vec::with_capacity(bobbers.len() * (3 + LINE_SEGMENTS));
    for b in bobbers {
        let at = b.render_pos(now_ms);
        cubes.push(Cube {
            center: [at[0], at[1] - 0.04, at[2]],
            size: [0.13, 0.09, 0.13],
            color: BOBBER_RED,
            glow: 0.15,
        });
        cubes.push(Cube {
            center: [at[0], at[1] + 0.045, at[2]],
            size: [0.12, 0.08, 0.12],
            color: BOBBER_WHITE,
            glow: 0.15,
        });
        cubes.push(Cube {
            center: [at[0], at[1] + 0.13, at[2]],
            size: [0.03, 0.1, 0.03],
            color: BOBBER_PIN,
            glow: 0.0,
        });
        let tip = peers.rod_tip_of(b.owner).unwrap_or(self_tip);
        let pts = BobberView::line_points(tip, [at[0], at[1] + 0.16, at[2]], LINE_SEGMENTS);
        for seg in pts.windows(2) {
            let mid = [
                (seg[0][0] + seg[1][0]) * 0.5,
                (seg[0][1] + seg[1][1]) * 0.5,
                (seg[0][2] + seg[1][2]) * 0.5,
            ];
            let dx = (seg[1][0] - seg[0][0]).abs().max(0.018) as f32;
            let dy = (seg[1][1] - seg[0][1]).abs().max(0.018) as f32;
            let dz = (seg[1][2] - seg[0][2]).abs().max(0.018) as f32;
            cubes.push(Cube {
                center: mid,
                size: [dx, dy, dz],
                color: LINE_COLOR,
                glow: 0.0,
            });
        }
    }
    cubes
}

fn own_rod_tip(out: &FrameOutput) -> [f64; 3] {
    let eye = out.camera.eye;
    let (sy, cy) = out.camera.yaw.sin_cos();
    let (sp, cp) = out.camera.pitch.sin_cos();
    let forward = glam::DVec3::new(f64::from(sy * cp), f64::from(sp), f64::from(-cy * cp));
    let right = glam::DVec3::new(f64::from(cy), 0.0, f64::from(sy));
    (eye + forward * 0.9 + right * 0.38 - glam::DVec3::Y * 0.2).to_array()
}
