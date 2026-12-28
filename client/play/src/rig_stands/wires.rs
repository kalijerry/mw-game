//! 架空线路的导线：每跨摆一串短杆连成下垂的弧线。近处画两根、段短，远处一根、段长。

use crate::game::VoxelGame;
use glam::{DVec3, Quat, Vec3};
use mw_factory_host::WireMark;
use mw_scene::voxel::rig::{crowd::Stand, Look, Placed};

/// 两格一段、四格一段的导线，和断线处的线头。
const NEAR_ROD: (&str, f64) = ("grid_wire", 2.);
const FAR_ROD: (&str, f64) = ("grid_wire_far", 4.);
const LOOSE_ROD: (&str, f64) = ("grid_wire_cut", 1.);
/// 跨段中点这么近（格）以内画两根。
const NEAR: f64 = 48.;
/// 再远就不画了。
const FAR: f64 = 192.;
/// 两根导线各离中线多远。
const APART: f64 = 0.4;
/// 挂线点在塔顶那一格里的高度。
const HANG: f64 = 0.55;
/// 一帧最多摆多少段。
const MOST: usize = 2000;

/// 一段短杆：从哪摆起、朝哪。
type Piece = (DVec3, Vec3);

fn anchor(cell: [i64; 3]) -> DVec3 {
    DVec3::new(
        cell[0] as f64 + 0.5,
        cell[1] as f64 + HANG,
        cell[2] as f64 + 0.5,
    )
}

/// 沿 `point`（参数 0..=1）每隔不超过 `rod` 格摆一段。
fn chain(point: impl Fn(f64) -> DVec3, length: f64, rod: f64, out: &mut Vec<Piece>) {
    let n = (length / rod).ceil().max(1.) as u32;
    for i in 0..n {
        let from = point(f64::from(i) / f64::from(n));
        let to = point(f64::from(i + 1) / f64::from(n));
        out.push((from, (to - from).as_vec3().normalize_or_zero()));
    }
}

/// 一跨导线要摆的全部短杆和用哪种杆；`eye` 是看的人在哪。
fn pieces(mark: &WireMark, eye: DVec3) -> Option<((&'static str, f64), Vec<Piece>)> {
    let (a, b) = (anchor(mark.from), anchor(mark.to));
    let away = eye.distance(a.lerp(b, 0.5));
    if away > FAR {
        return None;
    }
    let along = b - a;
    let side = DVec3::new(-along.z, 0., along.x).normalize_or_zero() * APART;
    let mut out = Vec::new();
    if mark.broken {
        // 线头往外伸一点就垂下来。
        let drop = |t: f64| a + along * t - DVec3::Y * (3. * t * t);
        for off in [side, -side] {
            chain(|t| drop(t) + off, 4.5, LOOSE_ROD.1, &mut out);
        }
        return Some((LOOSE_ROD, out));
    }
    let length = along.length();
    let sag = (length * 0.07).min(1.6);
    let curve = |t: f64| a + along * t - DVec3::Y * (4. * sag * t * (1. - t));
    let (rod, offsets): (_, &[DVec3]) = if away <= NEAR {
        (NEAR_ROD, &[side, -side])
    } else {
        (FAR_ROD, &[DVec3::ZERO])
    };
    for &off in offsets {
        chain(|t| curve(t) + off, length, rod.1, &mut out);
    }
    Some((rod, out))
}

/// 短杆在造型里沿 x 从 0 伸出，截面居中在 (0.5, 0.5)；换算成摆放的角和转角。
fn placed((from, dir): Piece, seconds: f32) -> Placed {
    let tilt = Quat::from_rotation_arc(Vec3::X, dir);
    let axis = (tilt * Vec3::new(0., 0.5, 0.5)).as_dvec3();
    Placed {
        at: (from - axis).to_array(),
        turns: 0,
        tilt,
        look: Look::Run,
        seconds,
        clock: seconds,
        light: [0, 255],
    }
}

impl VoxelGame {
    /// 附近的导线，画面用。
    pub(super) fn wire_stands(&self, now_ms: u64) -> Vec<Stand> {
        let marks = self.wires();
        if marks.is_empty() {
            return Vec::new();
        }
        let book = &self.models.rigs;
        let eye = self.player().body.pos;
        let seconds = (now_ms % super::WRAP_MS) as f32 / 1000.;
        let mut out = Vec::new();
        for (n, mark) in marks.iter().enumerate() {
            let Some(((name, _), rods)) = pieces(mark, eye) else {
                continue;
            };
            let Some((rig, _)) = book.find(name) else {
                continue;
            };
            let id = 0x5749_5245_0000_0000 | (n as u64) << 16;
            out.extend(rods.into_iter().enumerate().map(|(i, rod)| Stand {
                id: id + i as u64,
                rig,
                placed: placed(rod, seconds),
            }));
            if out.len() >= MOST {
                break;
            }
        }
        out.truncate(MOST);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mark(broken: bool) -> WireMark {
        WireMark {
            from: [0, 70, 0],
            to: [16, 70, 0],
            broken,
        }
    }

    #[test]
    fn a_span_sags_and_thins_out_with_distance() {
        let near = pieces(&mark(false), DVec3::new(8., 70., 0.)).unwrap().1;
        assert_eq!(near.len(), 16);
        let low = near.iter().map(|p| p.0.y).fold(f64::MAX, f64::min);
        assert!(low < 69.6, "{low}");
        let far = pieces(&mark(false), DVec3::new(8., 70., 100.)).unwrap().1;
        assert_eq!(far.len(), 4);
        assert!(pieces(&mark(false), DVec3::new(8., 70., 300.)).is_none());
    }

    #[test]
    fn a_loose_end_points_downwards() {
        let loose = WireMark {
            to: [3, 70, 0],
            ..mark(true)
        };
        let (rod, out) = pieces(&loose, DVec3::new(0., 70., 0.)).unwrap();
        assert_eq!(rod, LOOSE_ROD);
        assert!(out.last().unwrap().1.y < -0.5);
    }
}
