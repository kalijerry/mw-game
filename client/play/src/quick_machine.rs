//! 不开窗口的机器操作：手持原料或燃料右键直接放入，空手潜行右键取出成品，
//! 流向扳手潜行右键复制配方和各面进出、右键粘贴；
//! 没复制过时扳手右键切换点到的那个面。

#[cfg(feature = "factory")]
use mw_machine::{FaceMode, FACE_STEPS};

#[cfg(feature = "factory")]
pub(crate) fn face_text(face: usize, mode: FaceMode) -> String {
    const SIDES: [&str; 6] = ["east", "west", "up", "down", "south", "north"];
    let side = crate::i18n::tr(&format!("play.face.{}", SIDES[face]));
    let key = match mode {
        FaceMode::Both => "play.face.both",
        FaceMode::In => "play.face.in",
        FaceMode::Out => "play.face.out",
        FaceMode::Closed => "play.face.closed",
    };
    let mode = crate::i18n::tr(key);
    crate::i18n::tr_args("play.face.line", &[("side", &side), ("mode", &mode)])
}

/// 改过进出的面列成一行，全通时为 `None`。
#[cfg(feature = "factory")]
pub(crate) fn face_summary(faces: u16) -> Option<String> {
    let list: Vec<String> = (0..FACE_STEPS.len())
        .map(|face| (face, FaceMode::of(faces, face)))
        .filter(|&(_, mode)| mode != FaceMode::Both)
        .map(|(face, mode)| face_text(face, mode))
        .collect();
    (!list.is_empty()).then(|| list.join("  "))
}
