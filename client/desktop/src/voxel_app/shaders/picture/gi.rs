//! 菜单到内置间接光参数的转换。快速光栅不保留上次的自定义值。
use mw_graphics::voxel::gi::{Occlusion, Sampling, Settings};
use mw_graphics::Renderer;
use mw_ui::settings::picture::{GiPrefs, Occlusion as Choice};

fn convert(p: GiPrefs) -> Settings {
    Settings {
        enabled: p.enabled,
        occlusion: match p.occlusion {
            Choice::Off => Occlusion::Off,
            Choice::Screen => Occlusion::Screen,
            Choice::Horizon => Occlusion::Horizon,
        },
        sampling: Sampling {
            samples: p.samples,
            full: p.full,
            multi: p.multi,
            bleed: p.bleed,
            denoise: p.denoise,
        },
    }
}

pub(super) fn sync(gpu: &mut Renderer, prefs: Option<GiPrefs>) {
    if let Some((v, _)) = gpu.voxels() {
        v.set_gi_settings(convert(prefs.unwrap_or_default()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_matches_renderer_defaults_and_overrides() {
        assert_eq!(convert(GiPrefs::default()), Settings::default());
        let s = convert(GiPrefs {
            enabled: Some(true),
            occlusion: Choice::Screen,
            full: true,
            samples: 8,
            multi: false,
            bleed: 30,
            denoise: false,
        });
        assert_eq!(s.enabled, Some(true));
        assert_eq!(s.occlusion, Occlusion::Screen);
        assert_eq!(
            s.sampling,
            Sampling {
                samples: 8,
                full: true,
                multi: false,
                bleed: 30,
                denoise: false
            }
        );
    }
}
