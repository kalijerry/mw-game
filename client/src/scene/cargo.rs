//! Cargo moving inside pipes and belts, drawn as small cubes. The scene only
//! knows plain integers; the caller converts logistics data into these marks.
use super::Cube;
use mw_world::Coord;

/// One packet inside one route cell. `from` and `to` are neighbour cells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CargoMark {
    pub cell: [Coord; 3],
    pub from: Option<[Coord; 3]>,
    pub to: Option<[Coord; 3]>,
    /// 0 at the entry edge, 1000 at the exit edge.
    pub permille: u32,
    pub count: u32,
    pub color: u32,
}

/// Liquid in one pipe cell, running from `from` to `to` when `flowing`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FluidMark {
    pub cell: [Coord; 3],
    pub from: Option<[Coord; 3]>,
    pub to: Option<[Coord; 3]>,
    pub color: u32,
    pub flowing: bool,
}

/// A liquid band hugs the outside of the pipe, a little wider than the pipe
/// itself so the pipe's own walls do not hide it.
const BAND_SIDE: f32 = 0.54;
/// Length of one band along the pipe.
const BAND_LONG: f32 = 0.12;
/// Bands in one cell.
const BANDS: u32 = 2;
/// Liquid runs this many cells a second on screen, whatever the real rate.
const FLOW_CELLS_PER_S: u64 = 1;

fn center(c: [Coord; 3]) -> [f32; 3] {
    c.map(|v| v as f32 + 0.5)
}

fn toward(c: [Coord; 3], n: [Coord; 3], k: f32) -> [f32; 3] {
    let (a, b) = (center(c), center(n));
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * k)
}

/// Where a packet sits. Entry and exit edges are cell-face midpoints; a side
/// with no neighbour mirrors the other one so a straight run stays straight.
fn position(m: &CargoMark) -> [f32; 3] {
    let mid = center(m.cell);
    let (entry, exit) = match (m.from, m.to) {
        (Some(f), Some(t)) => (toward(m.cell, f, 0.5), toward(m.cell, t, 0.5)),
        (None, Some(t)) => (toward(m.cell, t, -0.5), toward(m.cell, t, 0.5)),
        (Some(f), None) => (toward(m.cell, f, 0.5), toward(m.cell, f, -0.5)),
        (None, None) => (mid, mid),
    };
    let k = m.permille.min(1_000) as f32 / 1_000.;
    [0, 1, 2].map(|i| entry[i] + (exit[i] - entry[i]) * k)
}

/// 漏斗腰部比 `[4,4,4]..[12,10,12]`（宽 0.50）略粗，色圈才不被漏斗本体挡住。
const HOPPER_WAIST: f32 = 0.56;
const HOPPER_WAIST_H: f32 = 0.14;
/// 漏斗出口嘴宽 0.25，套在外面滑出的色块略宽，四面都能看清。
const HOPPER_SPOUT_W: f32 = 0.30;
const HOPPER_SPOUT_L: f32 = 0.12;

/// 漏斗搬运标记（`from == cell` 或 `to == cell`）：贴着漏斗外沿画，避免被实体方块遮住。
fn hopper_cube(m: &CargoMark) -> Option<Cube> {
    let k = f64::from(m.permille.min(1_000)) / 1_000.;
    let base = m.cell.map(|v| v as f64 + 0.5);
    let (center, size) = match (m.from, m.to) {
        // 从上方吸入漏斗：色圈沿漏斗腰部（y = 0.25..0.625）从上往下滑。
        (Some(from), Some(to)) if to == m.cell && from != m.cell => (
            [base[0], m.cell[1] as f64 + 0.55 - 0.23 * k, base[2]],
            [HOPPER_WAIST, HOPPER_WAIST_H, HOPPER_WAIST],
        ),
        // 从漏斗送出：沿朝下的底嘴或水平铜嘴往外滑。
        (Some(from), Some(to)) if from == m.cell && to != m.cell => {
            let d = [0, 1, 2].map(|i| (to[i] - m.cell[i]).signum());
            if d[1] < 0 {
                (
                    [base[0], m.cell[1] as f64 + 0.22 - 0.16 * k, base[2]],
                    [HOPPER_SPOUT_W, HOPPER_SPOUT_L, HOPPER_SPOUT_W],
                )
            } else {
                let axis = (0..3).find(|&i| d[i] != 0).unwrap_or(2);
                let dist = 0.24 + 0.20 * k;
                let mut size = [HOPPER_SPOUT_W; 3];
                size[axis] = HOPPER_SPOUT_L;
                (
                    [
                        base[0] + d[0] as f64 * dist,
                        m.cell[1] as f64 + 0.375,
                        base[2] + d[2] as f64 * dist,
                    ],
                    size,
                )
            }
        }
        _ => return None,
    };
    Some(Cube {
        center,
        size,
        color: m.color,
        glow: 0.15,
    })
}

/// One cube per packet, a little bigger for fuller packets.
pub fn cargo_cubes(marks: &[CargoMark]) -> Vec<Cube> {
    marks
        .iter()
        .map(|m| {
            if let Some(cube) = hopper_cube(m) {
                return cube;
            }
            // 一件也要远远看得见；八件封顶，不超出管子的框。
            let side = 0.26 + 0.025 * (m.count.clamp(1, 8) - 1) as f32;
            Cube {
                center: position(m).map(f64::from),
                size: [side; 3],
                color: m.color,
                glow: 0.,
            }
        })
        .collect()
}

/// The axis the pipe runs along where `drop` sits: toward the neighbour of the
/// half it is in.
fn run_axis(m: &CargoMark) -> Option<usize> {
    let side = if m.permille < 500 {
        m.from.or(m.to)
    } else {
        m.to.or(m.from)
    }?;
    (0..3).find(|&i| side[i] != m.cell[i])
}

/// Coloured bands marching along each pipe cell. A flowing cell moves them
/// downstream with `ms`; a standing one holds them still.
pub fn flow_cubes(marks: &[FluidMark], ms: u64) -> Vec<Cube> {
    let gap = 1_000 / BANDS;
    let step = ((ms * FLOW_CELLS_PER_S) % u64::from(gap)) as u32;
    marks
        .iter()
        .flat_map(|m| {
            (0..BANDS).map(move |i| {
                let at = if m.flowing { step } else { gap / 2 };
                let band = CargoMark {
                    cell: m.cell,
                    from: m.from,
                    to: m.to,
                    permille: at + i * gap,
                    count: 1,
                    color: m.color,
                };
                let mut size = [BAND_SIDE; 3];
                if let Some(axis) = run_axis(&band) {
                    size[axis] = BAND_LONG;
                }
                Cube {
                    center: position(&band).map(f64::from),
                    size,
                    color: m.color,
                    glow: if m.flowing { 0.4 } else { 0. },
                }
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mark(from: Option<[Coord; 3]>, to: Option<[Coord; 3]>, permille: u32) -> CargoMark {
        CargoMark {
            cell: [1, 0, 0],
            from,
            to,
            permille,
            count: 4,
            color: 0xffffff,
        }
    }

    #[test]
    fn packet_moves_from_entry_edge_to_exit_edge() {
        let (f, t) = (Some([0, 0, 0]), Some([2, 0, 0]));
        assert_eq!(position(&mark(f, t, 0)), [1.0, 0.5, 0.5]);
        assert_eq!(position(&mark(f, t, 500)), [1.5, 0.5, 0.5]);
        assert_eq!(position(&mark(f, t, 1_000)), [2.0, 0.5, 0.5]);
    }

    #[test]
    fn open_ends_continue_straight_and_lone_cell_centres() {
        assert_eq!(position(&mark(None, Some([2, 0, 0]), 0)), [1.0, 0.5, 0.5]);
        assert_eq!(
            position(&mark(Some([0, 0, 0]), None, 1_000)),
            [2.0, 0.5, 0.5]
        );
        assert_eq!(position(&mark(None, None, 700)), [1.5, 0.5, 0.5]);
        assert_eq!(position(&mark(None, None, 5_000)), [1.5, 0.5, 0.5]);
    }

    #[test]
    fn corners_cut_between_the_two_face_midpoints() {
        let p = position(&mark(Some([0, 0, 0]), Some([1, 0, 1]), 500));
        assert_eq!(p, [1.25, 0.5, 0.75]);
    }

    #[test]
    fn size_grows_with_count_and_is_capped_and_repeatable() {
        let mut m = mark(None, None, 0);
        let sizes: Vec<f32> = [1, 4, 8, 99]
            .iter()
            .map(|&c| {
                m.count = c;
                cargo_cubes(&[m])[0].size[0]
            })
            .collect();
        assert!(sizes[0] < sizes[1] && sizes[1] < sizes[2]);
        assert_eq!(sizes[2], sizes[3]);
        assert_eq!(cargo_cubes(&[m]), cargo_cubes(&[m]));
    }

    #[test]
    fn drops_run_downstream_and_stand_still_when_the_flow_stops() {
        let mark = |flowing| FluidMark {
            cell: [1, 0, 0],
            from: Some([0, 0, 0]),
            to: Some([2, 0, 0]),
            color: 0x2060ff,
            flowing,
        };
        let x = |flowing, ms| flow_cubes(&[mark(flowing)], ms)[0].center[0];
        assert!(x(true, 300) > x(true, 100), "downstream is +x");
        assert_eq!(x(false, 100), x(false, 700));
        let bands = flow_cubes(&[mark(true)], 0);
        assert_eq!(bands.len(), 2);
        assert_eq!(bands[0].size, [BAND_LONG, BAND_SIDE, BAND_SIDE]);
    }

    #[test]
    fn hopper_marks_wrap_outside_funnel_and_spouts() {
        let cell: [Coord; 3] = [10, 4, -2];
        let pull = |permille| CargoMark {
            cell,
            from: Some([10, 5, -2]),
            to: Some(cell),
            permille,
            count: 1,
            color: 0xd97b4a,
        };
        let (p0, p1) = (cargo_cubes(&[pull(0)])[0], cargo_cubes(&[pull(1_000)])[0]);
        assert!(p0.size[0] > 0.5 && p0.size[2] > 0.5);
        assert!(p0.center[1] > p1.center[1]);
        assert!(p0.center[1] + f64::from(p0.size[1]) / 2. <= 4.625 + 1e-6);
        assert!(p1.center[1] - f64::from(p1.size[1]) / 2. >= 4.25 - 1e-6);

        let push_north = |permille| CargoMark {
            cell,
            from: Some(cell),
            to: Some([10, 4, -3]),
            permille,
            count: 1,
            color: 0xd6d6de,
        };
        let (n0, n1) = (
            cargo_cubes(&[push_north(0)])[0],
            cargo_cubes(&[push_north(1_000)])[0],
        );
        assert!(n0.center[2] > n1.center[2], "slides toward north spout");
        assert!(n1.center[2] - f64::from(n1.size[2]) / 2. >= -2.0 - 1e-6);
        assert_eq!(n0.size, [HOPPER_SPOUT_W, HOPPER_SPOUT_W, HOPPER_SPOUT_L]);

        let push_down = |permille| CargoMark {
            cell,
            from: Some(cell),
            to: Some([10, 3, -2]),
            permille,
            count: 1,
            color: 0x35353a,
        };
        let (d0, d1) = (
            cargo_cubes(&[push_down(0)])[0],
            cargo_cubes(&[push_down(1_000)])[0],
        );
        assert!(d0.center[1] > d1.center[1]);
        assert!(d1.center[1] - f64::from(d1.size[1]) / 2. >= 4.0 - 1e-6);
        assert_eq!(d0.size, [HOPPER_SPOUT_W, HOPPER_SPOUT_L, HOPPER_SPOUT_W]);
    }
}
