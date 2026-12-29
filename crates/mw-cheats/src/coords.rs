//! 命令坐标解析与求值：支持绝对坐标、相对坐标（`~`）与视线局部坐标（`^`）。
//!
//! 局部坐标按右手正交基（`^left ^up ^forward`）求值，约定 `yaw = 0` 朝向 `+Z`、
//! `yaw = 90°` 朝向 `-X`，`pitch > 0` 向下俯视。局部坐标不得与绝对/相对坐标混用。

use mw_coord::{floor, Coord, HORIZONTAL_LIMIT};
use std::fmt;

/// 单个坐标轴上的表达式。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CoordAxis {
    /// 绝对世界坐标。
    Absolute(f64),
    /// 相对于执行原点的偏移（`~` 或 `~偏移`）。
    Relative(f64),
    /// 相对于执行者视线局部正交基的偏移（`^` 或 `^偏移`）。
    Local(f64),
}

impl CoordAxis {
    /// 解析单个坐标词；只允许有限浮点数。
    pub fn parse(raw: &str) -> Result<Self, CoordError> {
        if let Some(rest) = raw.strip_prefix('~') {
            return Ok(Self::Relative(parse_opt_offset(rest, raw)?));
        }
        if let Some(rest) = raw.strip_prefix('^') {
            return Ok(Self::Local(parse_opt_offset(rest, raw)?));
        }
        let v = parse_finite(raw)?;
        Ok(Self::Absolute(v))
    }

    /// 是否为局部视线坐标（`^`）。
    #[must_use]
    pub const fn is_local(self) -> bool {
        matches!(self, Self::Local(_))
    }
}

/// 三维命令坐标表达式。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CommandPos {
    /// 三根轴（世界序 `[x, y, z]`，或局部序 `[left, up, forward]`）。
    pub axes: [CoordAxis; 3],
}

/// 命令坐标解析或求值时的错误。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CoordError {
    /// 坐标字面量非法或非有限值。
    InvalidNumber(String),
    /// 局部坐标（`^`）与绝对/相对坐标混用。
    MixedLocalAndWorld,
    /// 求值结果超出水平世界边界或非有限值。
    OutOfBounds,
}

impl fmt::Display for CoordError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidNumber(raw) => write!(f, "invalid coordinate: {raw}"),
            Self::MixedLocalAndWorld => {
                f.write_str("cannot mix local (^) and world/relative (~) coordinates")
            }
            Self::OutOfBounds => f.write_str("coordinate out of world bounds"),
        }
    }
}

impl std::error::Error for CoordError {}

/// 命令执行时的空间参考系。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ExecFrame {
    /// 原点世界坐标 `[x, y, z]`。
    pub origin: [f64; 3],
    /// 偏航角（弧度），`0` 朝 `+Z`，`+π/2` 朝 `-X`。
    pub yaw_rad: f64,
    /// 俯仰角（弧度），正值向下俯视，负值向上仰视。
    pub pitch_rad: f64,
}

impl ExecFrame {
    /// 用角度制偏航/俯仰构造参考系。
    #[must_use]
    pub fn from_degrees(origin: [f64; 3], yaw_deg: f64, pitch_deg: f64) -> Self {
        Self {
            origin,
            yaw_rad: yaw_deg.to_radians(),
            pitch_rad: pitch_deg.to_radians(),
        }
    }

    /// 构造无旋转（朝向 `+Z`、水平视线）的参考系。
    #[must_use]
    pub const fn at(origin: [f64; 3]) -> Self {
        Self {
            origin,
            yaw_rad: 0.0,
            pitch_rad: 0.0,
        }
    }
}

impl CommandPos {
    /// 解析三个坐标词（`x y z` 或 `^left ^up ^forward`）。
    pub fn parse(xs: &str, ys: &str, zs: &str) -> Result<Self, CoordError> {
        let axes = [
            CoordAxis::parse(xs)?,
            CoordAxis::parse(ys)?,
            CoordAxis::parse(zs)?,
        ];
        let local_count = axes.iter().filter(|a| a.is_local()).count();
        if local_count != 0 && local_count != 3 {
            return Err(CoordError::MixedLocalAndWorld);
        }
        Ok(Self { axes })
    }

    /// 从空白分隔切片解析（必须恰好 3 项）。
    pub fn parse_slice(args: &[&str]) -> Result<Self, CoordError> {
        match args {
            [x, y, z] => Self::parse(x, y, z),
            _ => Err(CoordError::InvalidNumber(args.join(" "))),
        }
    }

    /// 按执行参考系求值为双精度世界坐标，并校验水平边界。
    pub fn eval(&self, frame: &ExecFrame) -> Result<[f64; 3], CoordError> {
        let out = if self.axes[0].is_local() {
            let [left_off, up_off, fwd_off] = match self.axes {
                [CoordAxis::Local(l), CoordAxis::Local(u), CoordAxis::Local(f)] => [l, u, f],
                _ => return Err(CoordError::MixedLocalAndWorld),
            };
            let (sy, cy) = frame.yaw_rad.sin_cos();
            let (sp, cp) = frame.pitch_rad.sin_cos();
            let forward = [-sy * cp, -sp, cy * cp];
            let up = [-sy * sp, cp, cy * sp];
            let left = [cy, 0.0, sy];
            [
                frame.origin[0] + left[0] * left_off + up[0] * up_off + forward[0] * fwd_off,
                frame.origin[1] + left[1] * left_off + up[1] * up_off + forward[1] * fwd_off,
                frame.origin[2] + left[2] * left_off + up[2] * up_off + forward[2] * fwd_off,
            ]
        } else {
            [
                eval_world_axis(self.axes[0], frame.origin[0])?,
                eval_world_axis(self.axes[1], frame.origin[1])?,
                eval_world_axis(self.axes[2], frame.origin[2])?,
            ]
        };
        if !out.iter().all(|v| v.is_finite()) {
            return Err(CoordError::OutOfBounds);
        }
        let limit = HORIZONTAL_LIMIT as f64;
        if out[0].abs() > limit || out[2].abs() > limit {
            return Err(CoordError::OutOfBounds);
        }
        Ok(out)
    }

    /// 按执行参考系求值并向下取整为 64 位 [`Coord`] 方块坐标。
    pub fn eval_block(&self, frame: &ExecFrame) -> Result<[Coord; 3], CoordError> {
        let p = self.eval(frame)?;
        Ok([
            floor(p[0]).ok_or(CoordError::OutOfBounds)?,
            floor(p[1]).ok_or(CoordError::OutOfBounds)?,
            floor(p[2]).ok_or(CoordError::OutOfBounds)?,
        ])
    }
}

fn eval_world_axis(axis: CoordAxis, origin: f64) -> Result<f64, CoordError> {
    match axis {
        CoordAxis::Absolute(v) => Ok(v),
        CoordAxis::Relative(d) => Ok(origin + d),
        CoordAxis::Local(_) => Err(CoordError::MixedLocalAndWorld),
    }
}

fn parse_opt_offset(rest: &str, raw: &str) -> Result<f64, CoordError> {
    if rest.is_empty() {
        return Ok(0.0);
    }
    let v = rest
        .parse::<f64>()
        .map_err(|_| CoordError::InvalidNumber(raw.to_owned()))?;
    if !v.is_finite() {
        return Err(CoordError::InvalidNumber(raw.to_owned()));
    }
    Ok(v)
}

fn parse_finite(raw: &str) -> Result<f64, CoordError> {
    let v = raw
        .parse::<f64>()
        .map_err(|_| CoordError::InvalidNumber(raw.to_owned()))?;
    if !v.is_finite() {
        return Err(CoordError::InvalidNumber(raw.to_owned()));
    }
    Ok(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(a: [f64; 3], b: [f64; 3]) {
        for i in 0..3 {
            assert!(
                (a[i] - b[i]).abs() < 1e-9,
                "axis {i}: got {}, expected {}",
                a[i],
                b[i]
            );
        }
    }

    #[test]
    fn absolute_and_relative_coordinates_evaluate() {
        let frame = ExecFrame::at([10.5, 64.0, -3.25]);
        let abs = CommandPos::parse("1", "2", "3").unwrap();
        assert_eq!(abs.eval(&frame).unwrap(), [1.0, 2.0, 3.0]);

        let rel = CommandPos::parse("~", "~-2.5", "~4.25").unwrap();
        approx(rel.eval(&frame).unwrap(), [10.5, 61.5, 1.0]);
        assert_eq!(rel.eval_block(&frame).unwrap(), [10, 61, 1]);
    }

    #[test]
    fn local_coordinates_follow_right_handed_basis() {
        let facing_south = ExecFrame::from_degrees([0.0, 0.0, 0.0], 0.0, 0.0);
        let fwd = CommandPos::parse("^", "^", "^5").unwrap();
        approx(fwd.eval(&facing_south).unwrap(), [0.0, 0.0, 5.0]);
        let left_up = CommandPos::parse("^2", "^3", "^0").unwrap();
        approx(left_up.eval(&facing_south).unwrap(), [2.0, 3.0, 0.0]);

        let facing_west = ExecFrame::from_degrees([10.0, 20.0, 30.0], 90.0, 0.0);
        approx(fwd.eval(&facing_west).unwrap(), [5.0, 20.0, 30.0]);

        let looking_down = ExecFrame::from_degrees([0.0, 10.0, 0.0], 0.0, 90.0);
        approx(fwd.eval(&looking_down).unwrap(), [0.0, 5.0, 0.0]);
        let up = CommandPos::parse("^", "^2", "^").unwrap();
        approx(up.eval(&looking_down).unwrap(), [0.0, 10.0, 2.0]);
    }

    #[test]
    fn rejects_mixed_local_non_finite_and_out_of_bounds() {
        assert_eq!(
            CommandPos::parse("^1", "~0", "0"),
            Err(CoordError::MixedLocalAndWorld)
        );
        assert!(CommandPos::parse("NaN", "0", "0").is_err());
        assert!(CommandPos::parse("~inf", "0", "0").is_err());
        let far = CommandPos::parse("200000000000", "0", "0").unwrap();
        assert_eq!(
            far.eval(&ExecFrame::at([0.0; 3])),
            Err(CoordError::OutOfBounds)
        );
    }

    #[test]
    fn supports_64_bit_world_coordinates_beyond_i32() {
        let big = 5_000_000_000.0;
        let frame = ExecFrame::at([big, 64.0, -big]);
        let rel = CommandPos::parse("~3", "~", "~-2").unwrap();
        assert_eq!(
            rel.eval_block(&frame).unwrap(),
            [5_000_000_003_i64, 64_i64, -5_000_000_002_i64]
        );
    }
}
