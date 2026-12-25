//! 设置页分段选择器选项枚举与写入映射（2–5 档离散枚举项）。

use crate::keybinds::accessibility::HoldMode;
use crate::settings::{
    Field, GroundCover, NeuralModel, ParticleDensity, SceneHintMode, Settings, ShaderTier,
    UiBrightness, UiStyle, UpscaleMethod,
};

/// 返回分段器字段的选项文案列表与当前选中下标。
pub(super) fn segmented_options(f: Field, s: &Settings) -> Option<(Vec<String>, usize)> {
    let tr = crate::i18n::tr;
    match f {
        Field::UiStyle => {
            let labels = vec![
                tr("settings.val.ui_auto"),
                tr("settings.val.ui_modern"),
                tr("settings.val.ui_classic"),
                tr("settings.val.ui_glass"),
            ];
            let idx = match s.appearance.style {
                UiStyle::Auto => 0,
                UiStyle::Modern => 1,
                UiStyle::Classic => 2,
                UiStyle::Glass => 3,
            };
            Some((labels, idx))
        }
        Field::UiBrightness => {
            let labels = vec![
                tr("settings.val.ui_system"),
                tr("settings.val.ui_light"),
                tr("settings.val.ui_dark"),
            ];
            let idx = match s.appearance.brightness {
                UiBrightness::System => 0,
                UiBrightness::Light => 1,
                UiBrightness::Dark => 2,
            };
            Some((labels, idx))
        }
        Field::Shaders => {
            let labels = ShaderTier::ALL.iter().map(|t| tr(t.label_key())).collect();
            let idx = ShaderTier::ALL
                .iter()
                .position(|&t| t == s.shaders)
                .unwrap_or(0);
            Some((labels, idx))
        }
        Field::UpscaleMethod => {
            let mut methods = vec![UpscaleMethod::Own, UpscaleMethod::General];
            if s.upscale.xess_installed {
                methods.push(UpscaleMethod::XessSr);
            }
            methods.push(UpscaleMethod::Ai);
            methods.push(UpscaleMethod::Neural);
            let labels = methods
                .iter()
                .map(|m| {
                    tr(match m {
                        UpscaleMethod::Own => "settings.val.upscale_own",
                        UpscaleMethod::General => "settings.val.upscale_general",
                        UpscaleMethod::XessSr => "settings.val.upscale_xess",
                        UpscaleMethod::Ai => "settings.val.upscale_ai",
                        UpscaleMethod::Neural => "settings.val.upscale_neural",
                    })
                })
                .collect();
            let cur = s.upscale.method();
            let idx = methods.iter().position(|&m| m == cur).unwrap_or(0);
            Some((labels, idx))
        }
        Field::NeuralModel => {
            let labels = vec![
                tr(NeuralModel::V2.label_key()),
                tr(NeuralModel::V1.label_key()),
            ];
            let idx = usize::from(s.upscale.neural_model == NeuralModel::V1);
            Some((labels, idx))
        }
        Field::Particles => {
            let labels = ParticleDensity::ALL
                .iter()
                .map(|p| tr(p.label_key()))
                .collect();
            let idx = ParticleDensity::ALL
                .iter()
                .position(|&p| p == s.particles)
                .unwrap_or(2);
            Some((labels, idx))
        }
        Field::SceneHints => {
            let all = SceneHintMode::ALL;
            let labels = all.iter().map(|m| tr(m.label_key())).collect();
            let idx = all.iter().position(|&m| m == s.scene_hints).unwrap_or(1);
            Some((labels, idx))
        }
        Field::GroundCover => {
            let labels = GroundCover::ALL.iter().map(|c| tr(c.label_key())).collect();
            let idx = GroundCover::ALL
                .iter()
                .position(|&c| c == s.ground_cover)
                .unwrap_or(2);
            Some((labels, idx))
        }
        Field::SneakMode | Field::SprintMode => {
            let labels = vec![tr("settings.val.hold"), tr("settings.val.toggle")];
            let mode = if f == Field::SneakMode {
                s.accessibility.sneak_mode
            } else {
                s.accessibility.sprint_mode
            };
            Some((labels, usize::from(mode == HoldMode::Toggle)))
        }
        Field::Language => {
            let labels = vec![tr("settings.lang.zh_cn"), tr("settings.lang.en_us")];
            Some((labels, usize::from(s.locale == "en_us")))
        }
        _ => None,
    }
}

/// 按分段器选中下标写入对应设置项，返回是否发生变更。
pub(super) fn apply_segmented(f: Field, idx: usize, s: &mut Settings) -> bool {
    let before = s.clone();
    match f {
        Field::UiStyle => {
            let all = [
                UiStyle::Auto,
                UiStyle::Modern,
                UiStyle::Classic,
                UiStyle::Glass,
            ];
            s.appearance.style = all[idx.min(all.len() - 1)];
        }
        Field::UiBrightness if !matches!(s.appearance.style, UiStyle::Classic | UiStyle::Glass) => {
            let all = [
                UiBrightness::System,
                UiBrightness::Light,
                UiBrightness::Dark,
            ];
            s.appearance.brightness = all[idx.min(all.len() - 1)];
        }
        Field::Shaders => {
            let t = idx.min(ShaderTier::ALL.len() - 1) as f32 / (ShaderTier::ALL.len() - 1) as f32;
            s.set_fraction(Field::Shaders, t);
        }
        Field::UpscaleMethod => {
            let mut methods = vec![UpscaleMethod::Own, UpscaleMethod::General];
            if s.upscale.xess_installed {
                methods.push(UpscaleMethod::XessSr);
            }
            methods.push(UpscaleMethod::Ai);
            methods.push(UpscaleMethod::Neural);
            let target = methods[idx.min(methods.len() - 1)];
            let on = s.upscale.temporal();
            s.upscale.method = target;
            s.upscale.temporal =
                Some(on || matches!(target, UpscaleMethod::Ai | UpscaleMethod::Neural));
        }
        Field::NeuralModel if s.upscale.method() == UpscaleMethod::Neural => {
            s.upscale.neural_model = if idx == 0 {
                NeuralModel::V2
            } else {
                NeuralModel::V1
            };
        }
        Field::Particles => {
            let t = idx.min(ParticleDensity::ALL.len() - 1) as f32
                / (ParticleDensity::ALL.len() - 1) as f32;
            s.set_fraction(Field::Particles, t);
        }
        Field::SceneHints => {
            s.scene_hints = SceneHintMode::ALL[idx.min(SceneHintMode::ALL.len() - 1)];
        }
        Field::GroundCover => {
            let t =
                idx.min(GroundCover::ALL.len() - 1) as f32 / (GroundCover::ALL.len() - 1) as f32;
            s.set_fraction(Field::GroundCover, t);
        }
        Field::SneakMode => {
            s.accessibility.sneak_mode = if idx == 0 {
                HoldMode::Hold
            } else {
                HoldMode::Toggle
            };
        }
        Field::SprintMode => {
            s.accessibility.sprint_mode = if idx == 0 {
                HoldMode::Hold
            } else {
                HoldMode::Toggle
            };
        }
        Field::Language => {
            s.locale = if idx == 0 { "zh_cn" } else { "en_us" }.to_owned();
            crate::i18n::sync_locale(&s.locale);
        }
        _ => {}
    }
    *s != before
}
