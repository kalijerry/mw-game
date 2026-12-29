//! 跃迁门工地轨道上离位吊机与冷源车的画面替换：拿走原位静置的造型，按游戏时间沿轨道摆出移动造型。

use crate::game::VoxelGame;
use glam::Quat;
use mw_factory_host::GateToolMark;
use mw_player::CellVec;
use mw_scene::voxel::rig::{crowd::Stand, Look, Placed};
use mw_world::{BlockPos, Coord};

/// 把离位工装对应的原位造型移走，并补上当前轨道位置处的造型。
fn place_marks(
    out: &mut Vec<Stand>,
    marks: &[GateToolMark],
    now_ms: u64,
    find: impl Fn(&str) -> Option<u32>,
    light_at: impl Fn([f64; 3], bool) -> Option<[u8; 2]>,
) {
    for mark in marks {
        let [hx, hy, hz] = mark.home_pos();
        let home_id = super::key(BlockPos::new(hx, hy, hz));
        let stolen = out
            .iter()
            .position(|s| s.id == home_id)
            .map(|idx| out.swap_remove(idx));
        let rig = stolen
            .as_ref()
            .map(|s| s.placed.turns)
            .zip(stolen.as_ref().map(|s| s.rig))
            .or_else(|| Some((0, find(mark.rig_name())?)));
        let Some((turns, rig)) = rig else {
            continue;
        };
        let fallback_light = stolen.map_or([0, 255], |s| s.placed.light);
        let at = mark.place();
        let light = light_at(at, mark.chiller).unwrap_or(fallback_light);
        let look = if mark.working { Look::Run } else { Look::Idle };
        let seconds = if mark.working {
            (now_ms % super::WRAP_MS) as f32 / 1000.
        } else {
            0.
        };
        let clock = ((now_ms + home_id % 4096) % super::WRAP_MS) as f32 / 1000.;
        out.push(Stand {
            id: home_id,
            rig,
            placed: Placed {
                at,
                turns,
                tilt: Quat::IDENTITY,
                look,
                seconds,
                clock,
                light,
            },
        });
    }
}

impl VoxelGame {
    /// 替换跃迁门轨道上正在支援其他方位的吊机与冷源车，单机与联机共用同一套插值。
    pub(super) fn apply_gate_tools(&self, out: &mut Vec<Stand>, now_ms: u64) {
        let marks = self.gate_tools();
        if marks.is_empty() {
            return;
        }
        let book = &self.models.rigs;
        let find = |name: &str| book.find(name).map(|(id, _)| id);
        let light_at = |at: [f64; 3], chiller: bool| {
            let tall: Coord = if chiller { 2 } else { 5 };
            let cell = CellVec::new(
                at[0].round() as Coord,
                at[1].floor() as Coord + tall,
                at[2].round() as Coord,
            );
            self.light_at(cell).map(|l| [l.block * 17, l.sky * 17])
        };
        place_marks(out, &marks, now_ms, find, light_at);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_factory_host::Side;

    fn sample(at: [f64; 3], id: u64, rig: u32, turns: u8) -> Stand {
        Stand {
            id,
            rig,
            placed: Placed {
                at,
                turns,
                tilt: Quat::IDENTITY,
                look: Look::Idle,
                seconds: 0.,
                clock: 0.,
                light: [17, 238],
            },
        }
    }

    #[test]
    fn displaced_tool_replaces_its_home_stand_and_keeps_facing() {
        let mark = GateToolMark {
            core: [10, 64, 20],
            chiller: false,
            home: Side::North,
            side: Side::East,
            travel_ms: 10_000,
            gone_ms: 5_000,
            moving: true,
            working: false,
        };
        let home_id = super::super::key(BlockPos::new(10, 64, 18));
        let mut out = vec![sample([10., 64., 18.], home_id, 42, 3)];
        place_marks(&mut out, &[mark], 12_500, |_| Some(99), |_, _| None);
        assert_eq!(out.len(), 1, "不能同时画原位和路上两台");
        assert_eq!(out[0].id, home_id);
        assert_eq!(out[0].rig, 42);
        assert_eq!(out[0].placed.turns, 3);
        assert_eq!(out[0].placed.at, [12., 64., 18.]);
        assert_eq!(out[0].placed.look, Look::Idle);
        assert_eq!(out[0].placed.seconds, 0.);
        assert_eq!(out[0].placed.light, [17, 238]);
    }

    #[test]
    fn offscreen_home_still_draws_moving_tool_and_switches_to_run_on_arrival() {
        let mark = GateToolMark {
            core: [0, 64, 0],
            chiller: true,
            home: Side::North,
            side: Side::East,
            travel_ms: 10_000,
            gone_ms: 10_000,
            moving: false,
            working: true,
        };
        let mut out = Vec::new();
        place_marks(
            &mut out,
            &[mark],
            4_500,
            |name| (name == "gate_chiller").then_some(7),
            |_, _| Some([34, 204]),
        );
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].rig, 7);
        assert_eq!(out[0].placed.at, [2., 64., 2.]);
        assert_eq!(out[0].placed.look, Look::Run);
        assert_eq!(out[0].placed.seconds, 4.5);
        assert_eq!(out[0].placed.light, [34, 204]);
    }
}
