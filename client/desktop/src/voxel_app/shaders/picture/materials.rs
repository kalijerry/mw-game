//! 帧常量接收材质参数，保留随档模式，由渲染器按实际档次判断是否可用。
use mw_graphics::{voxel::materials::Settings, Renderer};
use mw_ui::settings::picture::MaterialPrefs;

fn from_prefs(p: MaterialPrefs) -> Settings {
    Settings {
        enabled: p.enabled,
        normals: p.normals,
        metals: p.metals,
        scatter: p.scatter,
        parallax: p.parallax,
        wetness: p.wetness,
        pools: p.pools,
        ripples: p.ripples,
        soak_seconds: p.soak_seconds,
        dry_seconds: p.dry_seconds,
    }
}

pub(super) fn sync(gpu: &mut Renderer, prefs: Option<MaterialPrefs>) {
    if let Some((v, _)) = gpu.voxels() {
        let p = prefs.unwrap_or_default();
        v.set_material_settings(from_prefs(p));
        v.set_glass_optics(mw_graphics::voxel::GlassOptics {
            mode: p.glass_mode,
            reflection: p.glass_reflection,
            glass_focus: p.glass_focus,
            ice_focus: p.ice_focus,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn material_mapping_tracks_the_menu() {
        assert_eq!(from_prefs(MaterialPrefs::default()), Settings::default());
        let p = MaterialPrefs {
            enabled: Some(true),
            normals: 0.6,
            pools: 0.3,
            parallax: false,
            ..Default::default()
        };
        assert_eq!(
            from_prefs(p),
            Settings {
                enabled: Some(true),
                normals: 0.6,
                pools: 0.3,
                parallax: false,
                ..Default::default()
            }
        );
    }
}
