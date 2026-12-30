//! 挖掘裂纹叠加层的每帧更新，同时覆盖主世界、附着空间与远端玩家正在挖的方块。

use mw_graphics::Renderer;
use mw_net::DigMark;
use mw_play::FrameOutput;
use mw_scene::scene::crack::{crack_overlay_lit, CrackOverlay, CRACK_STAGES};
use mw_world::{coord3, BlockPos, Coord, AIR};
use std::collections::BTreeMap;

/// 计算本机这一帧正在挖掘的方块与裂纹阶段，供联机上报。
pub fn local_dig(out: &FrameOutput, game: &mw_play::VoxelGame) -> Option<DigMark> {
    let max_stage = (CRACK_STAGES - 1) as u8;
    if let Some(aim) = game.space_aim() {
        let fraction = aim.crack?;
        if fraction.is_nan() || fraction <= 0.0 {
            return None;
        }
        return Some(DigMark {
            space: Some(aim.space),
            cell: aim.cell,
            stage: mw_player::crack_stage(fraction).min(max_stage),
        });
    }
    let (Some(hit), mw_player::MiningEvent::Progress { fraction, .. }) = (out.target, out.mining)
    else {
        return None;
    };
    if fraction.is_nan() || fraction <= 0.0 {
        return None;
    }
    Some(DigMark {
        space: None,
        cell: hit.cell.to_array(),
        stage: mw_player::crack_stage(fraction).min(max_stage),
    })
}

/// 按 `(space, cell)` 去重并保留最高裂纹阶段，避免多人同挖一格时透明叠黑或深度竞争。
pub(crate) fn merge_remote(local: Option<DigMark>, remote: &[DigMark]) -> Vec<DigMark> {
    let mut merged: BTreeMap<(Option<u32>, [Coord; 3]), u8> = BTreeMap::new();
    for mark in remote {
        let key = (mark.space, mark.cell);
        let stage = mark.stage.min((CRACK_STAGES - 1) as u8);
        if let Some(loc) = local {
            if (loc.space, loc.cell) == key && loc.stage >= stage {
                continue;
            }
        }
        merged
            .entry(key)
            .and_modify(|cur| *cur = (*cur).max(stage))
            .or_insert(stage);
    }
    merged
        .into_iter()
        .map(|((space, cell), stage)| DigMark { space, cell, stage })
        .collect()
}

/// 把本机这一帧正在挖掘的方块裂纹交给渲染器（主世界与附着空间通用）。
pub fn set_crack(gpu: &mut Renderer, out: &FrameOutput, game: &mw_play::VoxelGame) {
    set_cracks(gpu, out, game, &[]);
}

/// 计算本机与远端玩家这一帧需要绘制的全部挖掘裂纹叠加层（后端无关）。
pub fn build_cracks(
    out: &FrameOutput,
    game: &mw_play::VoxelGame,
    remote: &[DigMark],
) -> Vec<CrackOverlay> {
    let pick = |p: [Coord; 3]| {
        game.light_at(p.into())
            .map(|l| [l.block as f32 / 15., l.sky as f32 / 15.])
    };
    let face_light = |cell: [Coord; 3], n: [Coord; 3]| {
        let nbr = std::array::from_fn(|i| cell[i] + n[i]);
        match (pick(cell), pick(nbr)) {
            (Some(a), Some(b)) => [a[0].max(b[0]), a[1].max(b[1])],
            (a, b) => a.or(b).unwrap_or([0., 1.]),
        }
    };
    let mut overlays: Vec<CrackOverlay> = Vec::new();
    let local_mark = local_dig(out, game);
    let merged = merge_remote(local_mark, remote);
    let skip_local = local_mark.is_some_and(|loc| {
        merged
            .iter()
            .any(|m| m.space == loc.space && m.cell == loc.cell && m.stage > loc.stage)
    });
    if !skip_local {
        let local_ov = if let Some(aim) = game.space_aim() {
            aim.crack.and_then(|fraction| {
                let mut ov = crack_overlay_lit(aim.cell, fraction, &aim.groups.concat(), |n| {
                    let mid = std::array::from_fn(|i| aim.cell[i] as f64 + 0.5 + f64::from(n[i]));
                    let world = mw_player::cell_at(aim.put(mid, [0.; 3]).0).to_array();
                    face_light(world, [0; 3])
                })?;
                ov.transform_with(|p| aim.put(p, [0.; 3]).0.to_array());
                Some(ov)
            })
        } else if let (Some(hit), mw_player::MiningEvent::Progress { fraction, .. }) =
            (out.target, out.mining)
        {
            let cell = hit.cell.to_array();
            let boxes = game.outline_groups(cell).concat();
            crack_overlay_lit(cell, fraction, &boxes, |n| face_light(cell, coord3(n)))
        } else {
            None
        };
        if let Some(ov) = local_ov {
            overlays.push(ov);
        }
    }
    for mark in merged {
        let fraction = (f32::from(mark.stage) + 0.5) / CRACK_STAGES as f32;
        let ov = match mark.space {
            None => {
                let pos = BlockPos::new(mark.cell[0], mark.cell[1], mark.cell[2]);
                if game.block(pos).is_none_or(|b| b == AIR) {
                    continue;
                }
                let boxes = game.outline_groups(mark.cell).concat();
                crack_overlay_lit(mark.cell, fraction, &boxes, |n| {
                    face_light(mark.cell, coord3(n))
                })
            }
            Some(space) => {
                let mid = mark.cell.map(|c| c as f32 + 0.5);
                if game.deck_point(space, mid).is_none() {
                    continue;
                }
                crack_overlay_lit(mark.cell, fraction, &[], |n| {
                    let p = std::array::from_fn(|i| mark.cell[i] as f32 + 0.5 + n[i] as f32);
                    match game.deck_point(space, p) {
                        Some(w) => face_light(mw_player::cell_at(w).to_array(), [0; 3]),
                        None => [0., 1.],
                    }
                })
                .map(|mut ov| {
                    ov.transform_with(|p| {
                        game.deck_point(space, p.map(|v| v as f32))
                            .map_or(p, |w| w.to_array())
                    });
                    ov
                })
            }
        };
        if let Some(ov) = ov {
            overlays.push(ov);
        }
    }
    overlays
}

/// 把本机与远端玩家正在挖掘的方块裂纹一并交给渲染器。
pub fn set_cracks(
    gpu: &mut Renderer,
    out: &FrameOutput,
    game: &mw_play::VoxelGame,
    remote: &[DigMark],
) {
    let overlays = build_cracks(out, game, remote);
    if let Some((voxels, _)) = gpu.voxels() {
        voxels.set_cracks(&overlays);
        voxels.set_armor_overlay(Some(game.armor_overlay()));
    }
}

/// 清除当前帧的方块裂纹叠加层。
pub fn clear_crack(gpu: &mut Renderer) {
    if let Some((voxels, _)) = gpu.voxels() {
        voxels.set_crack(None);
        voxels.set_armor_overlay(None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merge_remote_deduplicates_and_keeps_highest_stage() {
        let a = DigMark {
            space: None,
            cell: [1, 2, 3],
            stage: 2,
        };
        let b = DigMark { stage: 7, ..a };
        let c = DigMark {
            cell: [4, 2, 3],
            stage: 3,
            ..a
        };
        assert_eq!(merge_remote(None, &[a, b, c]), vec![b, c]);
        // 本机阶段不低于远端时不重复绘制。
        assert_eq!(merge_remote(Some(b), &[a, b, c]), vec![c]);
        // 远端阶段更高时保留远端。
        assert_eq!(merge_remote(Some(a), &[b]), vec![b]);
    }
}
