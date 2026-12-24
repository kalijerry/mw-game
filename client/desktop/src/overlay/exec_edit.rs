//! `//` 与 `/edit` 雕刻命令的翻译：`mw_chat::EditCmd` -> `mw_play::SculptRequest`。
//! 远端联机的雕刻入口（`voxel_app/remote_chat.rs`）在用，本机不再执行。

use mw_chat::{EditBrushCmd, EditCmd};
use mw_play::{SculptBrushRequest, SculptRequest};
use mw_world::Coord;

fn resolve_coords(at: [mw_chat::Coord; 3], origin: [Coord; 3]) -> [Coord; 3] {
    [
        at[0].resolve(origin[0] as f64).floor() as Coord,
        at[1].resolve(origin[1] as f64).floor() as Coord,
        at[2].resolve(origin[2] as f64).floor() as Coord,
    ]
}

pub(crate) fn sculpt_request(cmd: EditCmd, origin: [Coord; 3]) -> SculptRequest {
    match cmd {
        EditCmd::Help => SculptRequest::Help,
        EditCmd::Pos1(at) => SculptRequest::Pos1(at.map(|c| resolve_coords(c, origin))),
        EditCmd::Pos2(at) => SculptRequest::Pos2(at.map(|c| resolve_coords(c, origin))),
        EditCmd::Sel => SculptRequest::Sel,
        EditCmd::Size => SculptRequest::Size,
        EditCmd::Distr => SculptRequest::Distr,
        EditCmd::Expand { amount, dir } => SculptRequest::Expand { amount, dir },
        EditCmd::Contract { amount, dir } => SculptRequest::Contract { amount, dir },
        EditCmd::Shift { amount, dir } => SculptRequest::Shift { amount, dir },
        EditCmd::Inset { amount, horiz } => SculptRequest::Inset { amount, horiz },
        EditCmd::Outset { amount, horiz } => SculptRequest::Outset { amount, horiz },
        EditCmd::Set { pattern } => SculptRequest::Set { pattern },
        EditCmd::Replace { from, to } => SculptRequest::Replace { from, to },
        EditCmd::Walls { pattern } => SculptRequest::Walls { pattern },
        EditCmd::Faces { pattern } => SculptRequest::Faces { pattern },
        EditCmd::Hollow { thickness, pattern } => SculptRequest::Hollow { thickness, pattern },
        EditCmd::Overlay { pattern } => SculptRequest::Overlay { pattern },
        EditCmd::Line { pattern } => SculptRequest::Line { pattern },
        EditCmd::Stack { count, dir } => SculptRequest::Stack { count, dir },
        EditCmd::Move { dist, dir } => SculptRequest::Move { dist, dir },
        EditCmd::Copy => SculptRequest::Copy,
        EditCmd::Cut => SculptRequest::Cut,
        EditCmd::Paste { ignore_air } => SculptRequest::Paste { ignore_air },
        EditCmd::Rotate { degrees } => SculptRequest::Rotate { degrees },
        EditCmd::Flip { dir } => SculptRequest::Flip { dir },
        EditCmd::Sphere {
            pattern,
            radii,
            hollow,
        } => SculptRequest::Sphere {
            pattern,
            radii,
            hollow,
        },
        EditCmd::Cyl {
            pattern,
            rx,
            rz,
            height,
            hollow,
        } => SculptRequest::Cyl {
            pattern,
            rx,
            rz,
            height,
            hollow,
        },
        EditCmd::Pyramid {
            pattern,
            size,
            hollow,
        } => SculptRequest::Pyramid {
            pattern,
            size,
            hollow,
        },
        EditCmd::Smooth { iterations } => SculptRequest::Smooth { iterations },
        EditCmd::Naturalize => SculptRequest::Naturalize,
        EditCmd::Drain { radius } => SculptRequest::Drain { radius },
        EditCmd::Undo { steps } => SculptRequest::Undo { steps },
        EditCmd::Redo { steps } => SculptRequest::Redo { steps },
        EditCmd::Wand(want) => SculptRequest::Wand(want),
        EditCmd::Brush(brush) => SculptRequest::Brush(match brush {
            EditBrushCmd::Off => SculptBrushRequest::Off,
            EditBrushCmd::Sphere { pattern, radius } => {
                SculptBrushRequest::Sphere { pattern, radius }
            }
            EditBrushCmd::Cyl {
                pattern,
                radius,
                height,
            } => SculptBrushRequest::Cyl {
                pattern,
                radius,
                height,
            },
            EditBrushCmd::Smooth { radius, iterations } => {
                SculptBrushRequest::Smooth { radius, iterations }
            }
        }),
    }
}
