//! 桌面水面参数同步。
use mw_graphics::{voxel::WaterOptics, Renderer};
use mw_ui::settings::picture::WaterPrefs;

pub(super) fn sync(gpu: &mut Renderer, prefs: WaterPrefs) {
    if let Some((v, _)) = gpu.voxels() {
        v.set_water_profiles(prefs.profiles, prefs.parallax);
        let o = prefs.optics;
        v.set_water_optics(WaterOptics {
            refraction: o.refraction,
            bending: o.bending,
            sun: o.sun,
            dispersion: o.dispersion,
            from_above: o.from_above,
            from_below: o.from_below,
            beams: o.beams,
            puddles: o.puddles,
            range: o.range,
        });
    }
}
