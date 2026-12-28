//! 停工机器头顶的像素图标：深色底板上一个五乘五的图形，正对着看的人。
//!
//! 场景只认种类和位置；种类怎么定由调用方决定。图形和颜色一起区分种类，
//! 色弱的人靠图形也认得出。远处的图标放大一些。

use super::Cube;

/// 停工的种类。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sign {
    /// 缺料或缺燃料：向下的箭头。
    Starved,
    /// 电或传动不够：闪电。
    Unpowered,
    /// 产物放不下：装满的斗。
    Blocked,
    /// 等级或电压不对：叹号。
    WrongPower,
    /// 被停机或缺配套：两道竖杠。
    Halted,
}

impl Sign {
    /// 图形（从上往下五行，`#` 是亮点）和颜色。
    fn look(self) -> ([&'static str; 5], u32) {
        match self {
            Self::Starved => (["..#..", "..#..", "#.#.#", ".###.", "..#.."], 0xffd23c),
            Self::Unpowered => (["...#.", "..#..", ".###.", "..#..", ".#..."], 0xff4a3c),
            Self::Blocked => (["#...#", "#...#", "#####", "#####", "#####"], 0xff8a1e),
            Self::WrongPower => (["..#..", "..#..", "..#..", ".....", "..#.."], 0xb46cff),
            Self::Halted => ([".#.#.", ".#.#.", ".#.#.", ".#.#.", ".#.#."], 0x4aa8ff),
        }
    }
}

const PLATE: u32 = 0x1c2026;
/// 近处一个像素点的边长。
const DOT: f64 = 0.09;
/// 这么远以内按原大画，再远按距离放大。
const NEAR: f64 = 14.;
const MOST_GROWTH: f64 = 2.5;
/// 图标底边离机身顶面多高。
const LIFT: f64 = 0.3;

/// `top` 是机身顶面中点，`eye` 是看的人。
pub fn stall_cubes(signs: &[([f64; 3], Sign)], eye: [f64; 3]) -> Vec<Cube> {
    let mut out = Vec::new();
    for &(top, sign) in signs {
        let away: [f64; 3] = std::array::from_fn(|i| top[i] - eye[i]);
        let far = (away[0] * away[0] + away[1] * away[1] + away[2] * away[2]).sqrt();
        let dot = DOT * (far / NEAR).clamp(1., MOST_GROWTH);
        // 图标立在更正对视线的那个竖直面上。
        let depth = usize::from(away[0].abs() < away[2].abs()) * 2;
        let across = 2 - depth;
        // 看过去的左到右：朝 +z 看时东在左手边，朝 +x 看时南在右手边。
        let flip = if (across == 0) == (away[depth] > 0.) {
            -1.
        } else {
            1.
        };
        let cube = |column: i32, row: i32, back: f64, color: u32, glow: f32| {
            let mut center = top;
            center[across] += f64::from(column) * dot * flip;
            center[1] += LIFT + f64::from(3 - row) * dot;
            center[depth] += back * away[depth].signum();
            let mut size = [dot as f32; 3];
            size[depth] = (dot * 0.5) as f32;
            Cube {
                center,
                size,
                color,
                glow,
            }
        };
        let (rows, color) = sign.look();
        for row in -1..=5 {
            for column in -3..=3 {
                let lit = usize::try_from(row)
                    .ok()
                    .and_then(|r| rows.get(r))
                    .and_then(|line| line.as_bytes().get(usize::try_from(column + 2).ok()?))
                    == Some(&b'#');
                if lit {
                    out.push(cube(column, row, 0., color, 1.));
                } else {
                    out.push(cube(column, row, dot * 0.2, PLATE, 0.));
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Sign; 5] = [
        Sign::Starved,
        Sign::Unpowered,
        Sign::Blocked,
        Sign::WrongPower,
        Sign::Halted,
    ];

    #[test]
    fn every_kind_has_its_own_shape_and_colour() {
        for (i, a) in ALL.iter().enumerate() {
            for b in &ALL[i + 1..] {
                assert_ne!(a.look().0, b.look().0, "{a:?} {b:?}");
                assert_ne!(a.look().1, b.look().1, "{a:?} {b:?}");
            }
        }
    }

    #[test]
    fn the_icon_sits_above_the_machine_and_grows_with_distance() {
        let top = [0., 1., 0.];
        let draw = |z: f64| stall_cubes(&[(top, Sign::Halted)], [0., 1., z]);
        let near = draw(-4.);
        assert_eq!(near.len(), 7 * 7);
        assert!(near.iter().all(|c| c.center[1] > top[1]));
        assert!(draw(-60.)[0].size[0] > near[0].size[0]);
        // 放大到顶就不再变大。
        assert_eq!(draw(-600.)[0].size[0], draw(-6000.)[0].size[0]);
    }

    #[test]
    fn left_stays_left_from_either_side() {
        // 闪电右上左下：从南北两面看，最上面那个亮点都在看的人右手边。
        let lit = |eye: [f64; 3]| {
            let cubes = stall_cubes(&[([0.; 3], Sign::Unpowered)], eye);
            let top = cubes
                .iter()
                .filter(|c| c.glow > 0.)
                .max_by(|a, b| a.center[1].total_cmp(&b.center[1]));
            top.unwrap().center
        };
        // 朝 +z 看，右手边是 -x；朝 -z 看，右手边是 +x。
        assert!(lit([0., 0., -5.])[0] < 0.);
        assert!(lit([0., 0., 5.])[0] > 0.);
        // 朝 +x 看，右手边是 +z。
        assert!(lit([-5., 0., 0.])[2] > 0.);
    }
}
