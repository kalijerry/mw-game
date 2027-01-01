//! 局部灯影与火花设置应用于当前的体素渲染器。
use mw_graphics::{voxel::LampStyle, Renderer};
use mw_ui::settings::picture::LampPrefs;

pub(super) fn sync(gpu: &mut Renderer, p: LampPrefs) {
    if let Some((v, _)) = gpu.voxels() {
        v.set_lamp_style(LampStyle {
            enabled: p.enabled,
            shapes: p.shapes,
            saturation: p.saturation,
            receivers: p.receivers,
            mask: p.mask,
            flicker: p.flicker,
            sparks: p.sparks,
        });
    }
}
