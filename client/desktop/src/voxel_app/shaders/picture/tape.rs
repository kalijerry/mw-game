//! 只把当前显示的摄像机效果送到渲染器，保留防晕期间的原始选择。
use mw_graphics::{lens, Renderer};
use mw_ui::Settings;

pub(super) fn sync(gpu: &mut Renderer, settings: &Settings) {
    let t = settings.shown_tape();
    gpu.set_tape(lens::TapeSettings {
        gain: t.gain,
        smear: t.smear,
        shot: t.shot,
        dark: t.dark,
        blotches: t.blotches,
        columns: t.columns,
        defects: t.defects,
        chroma: t.chroma,
        bleed: t.bleed,
        blocks: t.blocks,
        ringing: t.ringing,
        dropout: t.dropout,
        interlace: t.interlace,
        hz50: t.hz50,
    });
}
