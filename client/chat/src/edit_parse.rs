//! 区域体素编辑命令（`//<子命令>` 与 `/edit <子命令>`）的参数解析。

use crate::command::{Command, Coord};
use crate::edit::{file_name, EditBrushCmd as Br, EditCmd as E};
use crate::parse::{coord, switch};
mod parse_edit_args_ops;
pub use parse_edit_args_ops::parse_edit_args;

fn bad() -> String {
    crate::i18n::tr("chat.err.edit_usage")
}

fn pos_u32(s: &str) -> Result<u32, String> {
    s.parse::<u32>().ok().filter(|&v| v >= 1).ok_or_else(bad)
}

fn parse_i32(s: &str) -> Result<i32, String> {
    s.parse::<i32>().map_err(|_| bad())
}

fn parse_pos(args: &[&str]) -> Result<Option<[Coord; 3]>, String> {
    match args {
        [] => Ok(None),
        [x, y, z] => Ok(Some([
            coord(x).ok_or_else(bad)?,
            coord(y).ok_or_else(bad)?,
            coord(z).ok_or_else(bad)?,
        ])),
        _ => Err(bad()),
    }
}

fn amt_dir(args: &[&str]) -> Result<(i32, Option<String>), String> {
    match args {
        [n] => Ok((parse_i32(n)?, None)),
        [n, d] => Ok((parse_i32(n)?, Some(d.to_lowercase()))),
        _ => Err(bad()),
    }
}

fn flag_amt(args: &[&str]) -> Result<(i32, bool), String> {
    match args {
        [n] => Ok((parse_i32(n)?, false)),
        ["-h", n] | [n, "-h"] => Ok((parse_i32(n)?, true)),
        _ => Err(bad()),
    }
}

fn opt_u32(args: &[&str], def: u32) -> Result<u32, String> {
    match args {
        [] => Ok(def),
        [n] => pos_u32(n),
        _ => Err(bad()),
    }
}

fn parse_brush(args: &[&str]) -> Result<Br, String> {
    let Some((&k, rest)) = args.split_first() else {
        return Err(bad());
    };
    let lc = |s: &str| s.to_lowercase();
    Ok(match (lc(k).as_str(), rest) {
        ("off" | "none", []) => Br::Off,
        ("sphere" | "s", [p]) => Br::Sphere {
            pattern: lc(p),
            radius: 3,
        },
        ("sphere" | "s", [p, r]) => Br::Sphere {
            pattern: lc(p),
            radius: pos_u32(r)?,
        },
        ("cyl" | "c", [p]) => Br::Cyl {
            pattern: lc(p),
            radius: 3,
            height: 1,
        },
        ("cyl" | "c", [p, r]) => Br::Cyl {
            pattern: lc(p),
            radius: pos_u32(r)?,
            height: 1,
        },
        ("cyl" | "c", [p, r, h]) => Br::Cyl {
            pattern: lc(p),
            radius: pos_u32(r)?,
            height: pos_u32(h)?,
        },
        ("smooth", []) => Br::Smooth {
            radius: 3,
            iterations: 1,
        },
        ("smooth", [r]) => Br::Smooth {
            radius: pos_u32(r)?,
            iterations: 1,
        },
        ("smooth", [r, it]) => Br::Smooth {
            radius: pos_u32(r)?,
            iterations: pos_u32(it)?,
        },
        _ => return Err(bad()),
    })
}

fn parse_sphere(rest: &[&str], hollow: bool) -> Result<E, String> {
    let (pattern, radii) = match rest {
        [p, r] => {
            let r = pos_u32(r)?;
            (p.to_lowercase(), [r, r, r])
        }
        [p, x, y, z] => (p.to_lowercase(), [pos_u32(x)?, pos_u32(y)?, pos_u32(z)?]),
        _ => return Err(bad()),
    };
    Ok(E::Sphere {
        pattern,
        radii,
        hollow,
    })
}

fn parse_cyl(rest: &[&str], hollow: bool) -> Result<E, String> {
    let (pattern, rx, rz, height) = match rest {
        [p, r] => {
            let r = pos_u32(r)?;
            (p.to_lowercase(), r, r, 1)
        }
        [p, r, h] => {
            let r = pos_u32(r)?;
            (p.to_lowercase(), r, r, pos_u32(h)?)
        }
        [p, x, z, h] => (p.to_lowercase(), pos_u32(x)?, pos_u32(z)?, pos_u32(h)?),
        _ => return Err(bad()),
    };
    Ok(E::Cyl {
        pattern,
        rx,
        rz,
        height,
        hollow,
    })
}

fn parse_rot(rest: &[&str]) -> Result<E, String> {
    let [d] = rest else {
        return Err(bad());
    };
    let degrees = parse_i32(d)?;
    if degrees % 90 != 0 {
        return Err(bad());
    }
    Ok(E::Rotate { degrees })
}

/// 解析 `//` 之后的文本（如 `pos1 0 64 0` 或空串）。
pub fn parse_edit(rest: &str) -> Result<Command, String> {
    let args: Vec<&str> = rest.split_whitespace().collect();
    parse_edit_args(&args)
}
