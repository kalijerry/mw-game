//! 从 `edit_parse` 拆出：`parse_edit_args`。

use super::*;

/// 解析 `/edit` 之后的参数切片。空切片返回 [`E::Help`]。
pub fn parse_edit_args(args: &[&str]) -> Result<Command, String> {
    let Some((&sub, rest)) = args.split_first() else {
        return Ok(Command::Edit(E::Help));
    };
    let lower = sub.to_lowercase();
    let lc = |s: &str| s.to_lowercase();
    let one = || match rest {
        [p] => Ok(lc(p)),
        _ => Err(bad()),
    };
    let none = |c| if rest.is_empty() { Ok(c) } else { Err(bad()) };
    let cmd = match lower.as_str() {
        "help" | "?" => none(E::Help)?,
        "pos1" => E::Pos1(parse_pos(rest)?),
        "pos2" => E::Pos2(parse_pos(rest)?),
        "sel" | "desel" => none(E::Sel)?,
        "size" => none(E::Size)?,
        "distr" => none(E::Distr)?,
        "expand" => {
            let (amount, dir) = amt_dir(rest)?;
            E::Expand { amount, dir }
        }
        "contract" => {
            let (amount, dir) = amt_dir(rest)?;
            E::Contract { amount, dir }
        }
        "shift" => {
            let (amount, dir) = amt_dir(rest)?;
            E::Shift { amount, dir }
        }
        "inset" => {
            let (amount, horiz) = flag_amt(rest)?;
            E::Inset { amount, horiz }
        }
        "outset" => {
            let (amount, horiz) = flag_amt(rest)?;
            E::Outset { amount, horiz }
        }
        "set" => E::Set { pattern: one()? },
        "replace" => match rest {
            [to] => E::Replace {
                from: None,
                to: lc(to),
            },
            [f, t] => E::Replace {
                from: Some(lc(f)),
                to: lc(t),
            },
            _ => return Err(bad()),
        },
        "walls" => E::Walls { pattern: one()? },
        "faces" => E::Faces { pattern: one()? },
        "hollow" => match rest {
            [] => E::Hollow {
                thickness: 1,
                pattern: None,
            },
            [t] => E::Hollow {
                thickness: pos_u32(t)?,
                pattern: None,
            },
            [t, p] => E::Hollow {
                thickness: pos_u32(t)?,
                pattern: Some(lc(p)),
            },
            _ => return Err(bad()),
        },
        "overlay" => E::Overlay { pattern: one()? },
        "line" => E::Line { pattern: one()? },
        "stack" => match rest {
            [n] => E::Stack {
                count: pos_u32(n)?,
                dir: None,
            },
            [n, d] => E::Stack {
                count: pos_u32(n)?,
                dir: Some(lc(d)),
            },
            _ => return Err(bad()),
        },
        "move" => {
            let (dist, dir) = amt_dir(rest)?;
            E::Move { dist, dir }
        }
        "copy" => none(E::Copy)?,
        "cut" => none(E::Cut)?,
        "paste" => match rest {
            [] => E::Paste { ignore_air: false },
            ["-a"] => E::Paste { ignore_air: true },
            _ => return Err(bad()),
        },
        "rotate" => parse_rot(rest)?,
        "flip" => match rest {
            [] => E::Flip { dir: None },
            [d] => E::Flip { dir: Some(lc(d)) },
            _ => return Err(bad()),
        },
        "sphere" | "hsphere" => parse_sphere(rest, lower == "hsphere")?,
        "cyl" | "hcyl" => parse_cyl(rest, lower == "hcyl")?,
        "pyramid" | "hpyramid" => match rest {
            [p, s] => E::Pyramid {
                pattern: lc(p),
                size: pos_u32(s)?,
                hollow: lower == "hpyramid",
            },
            _ => return Err(bad()),
        },
        "smooth" => E::Smooth {
            iterations: opt_u32(rest, 1)?,
        },
        "naturalize" => none(E::Naturalize)?,
        "drain" => match rest {
            [r] => E::Drain {
                radius: pos_u32(r)?,
            },
            _ => return Err(bad()),
        },
        "undo" => E::Undo {
            steps: opt_u32(rest, 1)?,
        },
        "redo" => E::Redo {
            steps: opt_u32(rest, 1)?,
        },
        "export" | "import" => {
            return match rest {
                [name] if file_name(name) => Ok(Command::Boxlist {
                    import: lower == "import",
                    name: (*name).into(),
                }),
                _ => Err(bad()),
            }
        }
        "wand" => match rest {
            [] => E::Wand(None),
            [s] => E::Wand(Some(switch(s).ok_or_else(bad)?)),
            _ => return Err(bad()),
        },
        "brush" => E::Brush(parse_brush(rest)?),
        _ => return Err(bad()),
    };
    Ok(Command::Edit(cmd))
}
