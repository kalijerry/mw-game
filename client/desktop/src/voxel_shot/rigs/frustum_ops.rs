//! 从 `rigs` 拆出：`frustum`、`draw`、`build` 等。

use super::*;

/// 与渲染器相同的视锥，以眼睛为原点，朝 `ahead` 看；`fov` 是竖直视角，弧度由场景层换算。
pub(super) fn frustum(size: [u32; 2], ahead: Vec3, fov: f32) -> Frustum {
    let aspect = size[0] as f32 / size[1] as f32;
    let lens = Mat4::perspective_rh(fov, aspect, 0.05, 2000.);
    Frustum::from_view_proj(lens * Mat4::look_at_rh(Vec3::ZERO, ahead, Vec3::Y))
}

pub(super) fn draw(
    gpu: &mut Renderer,
    size: [u32; 2],
    eye: Vec3,
    target: Vec3,
    fov: f32,
    seconds: f32,
    path: &Path,
) -> Result<(), String> {
    let ctx = egui::Context::default();
    let points = egui::vec2(size[0] as f32, size[1] as f32);
    let raw = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, points)),
        ..Default::default()
    };
    let frame = Frame {
        eye: eye.into(),
        forward: (target - eye).normalize(),
        up: Vec3::Y,
        seconds,
        landscape: &[],
        structures: &[],
        revision: 1,
        moving: &[],
        fov,
        far: 0.,
    };
    let full = ctx.run_ui(raw, |_| {});
    gpu.draw(&frame, &ctx, full, Some(path))
}

pub(super) fn build(game: &mut VoxelGame, base: CellVec, fills: &[(String, [i32; 3], [i32; 3])]) {
    for (name, lo, hi) in fills {
        let id = match name.as_str() {
            "air" => BlockId(0),
            _ => match game.registry().lookup(&format!("base:{name}")) {
                Some(id) => id,
                None => {
                    eprintln!("没有方块 {name}");
                    continue;
                }
            },
        };
        for y in lo[1]..=hi[1] {
            for z in lo[2]..=hi[2] {
                for x in lo[0]..=hi[0] {
                    let at = base + CellVec::from(coord3([x, y, z]));
                    game.set_block(BlockPos::new(at.x, at.y, at.z), id);
                }
            }
        }
    }
}

/// 推进到没有新网格为止，并留一份最新的区块网格。
pub(super) fn settle(
    stage: &mut Stage,
    gpu: &mut Renderer,
    keep: &mut BTreeMap<[Coord; 3], ChunkMesh>,
) {
    let deadline = Instant::now() + Duration::from_secs(120);
    let mut calm = 0;
    while calm < 30 && Instant::now() < deadline {
        let mut out = stage.frame(1. / 60.);
        let game = stage.game();
        out.removed.iter().for_each(|k| drop(keep.remove(k)));
        keep.extend(
            out.meshes
                .iter()
                .map(|m| (m.key.map(|v| v as Coord), m.clone())),
        );
        view::upload(gpu, game, &mut out);
        let s = game.stats();
        let busy = s.generating + s.meshing + s.lighting > 0
            || !game.player().body.on_ground
            || crate::voxel_grid::busy();
        calm = if out.meshes.is_empty() && !busy {
            calm + 1
        } else {
            0
        };
        std::thread::sleep(Duration::from_millis(4));
    }
}
