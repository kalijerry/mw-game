//! 内置最高档独立切换额外灯的着色器路径。
use super::Tier;
use std::ffi::OsStr;

const DISABLED: &str = "const LIGHT_BUDGET = false;";
const ENABLED: &str = "const LIGHT_BUDGET = true;";

pub(super) fn source(tier: Tier, source: &str) -> String {
    select_source(tier, source, std::env::var_os("MW_LIGHT_BUDGET").as_deref())
}

fn select_source(tier: Tier, source: &str, setting: Option<&OsStr>) -> String {
    if matches!(tier, Tier::Top | Tier::Cinema) && setting.is_none_or(|value| value == "1") {
        return source.replacen(DISABLED, ENABLED, 1);
    }
    source.to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shader_check::validate;
    use crate::voxel::overdraw;
    use crate::voxel::pack::{
        ShaderPack, BUILTIN, BUILTIN_HIGH, BUILTIN_LOW, BUILTIN_MEDIUM, BUILTIN_TOP,
    };

    #[test]
    fn light_budget_defaults_to_enabled_only_on_top() {
        for (tier, source) in [
            (Tier::Baseline, BUILTIN),
            (Tier::Low, BUILTIN_LOW),
            (Tier::Medium, BUILTIN_MEDIUM),
            (Tier::High, BUILTIN_HIGH),
            (Tier::Top, BUILTIN_TOP),
        ] {
            let default = select_source(tier, source, None);
            assert_eq!(select_source(tier, source, Some(OsStr::new("1"))), default);
            if tier == Tier::Top {
                assert_eq!(source.matches(DISABLED).count(), 1);
                assert_eq!(default.matches(ENABLED).count(), 1);
                assert_eq!(default.replace(ENABLED, DISABLED), source);
            } else {
                assert_eq!(default, source);
            }
        }
    }

    #[test]
    fn light_budget_off_and_unrecognized_settings_use_the_original_source() {
        for setting in ["0", "", "true", "2", " 1", "1 ", "１"] {
            assert_eq!(
                select_source(Tier::Top, BUILTIN_TOP, Some(OsStr::new(setting))),
                BUILTIN_TOP,
                "setting {setting:?}"
            );
        }
    }

    #[test]
    fn top_shaders_compile_with_default_and_rollback_sources() {
        for setting in [None, Some(OsStr::new("0"))] {
            let pack = ShaderPack {
                source: select_source(Tier::Top, BUILTIN_TOP, setting),
                ..ShaderPack::builtin_top()
            };
            for dual in [false, true] {
                let compiled = pack.compiled(dual);
                let counted = overdraw::source(&pack, "Solid", dual);
                assert!(counted.starts_with(&compiled));
                validate(&compiled).unwrap();
                validate(&counted).unwrap();
            }
        }
    }
}
