//! 需要在淡入淡出期间用体素网格承担未分到阴影图的部分。
use super::super::pack::Tier;
use std::{ffi::OsStr, sync::OnceLock};

pub(super) fn enabled(tier: Tier, lamp_rays: bool) -> bool {
    static REQUESTED: OnceLock<bool> = OnceLock::new();
    let requested =
        *REQUESTED.get_or_init(|| requested(std::env::var_os("MW_SHADOW_RESERVOIR").as_deref()));
    supported(tier, lamp_rays) && requested
}

fn supported(tier: Tier, lamp_rays: bool) -> bool {
    matches!(tier, Tier::High | Tier::Top | Tier::Cinema) && lamp_rays
}

fn requested(value: Option<&OsStr>) -> bool {
    value.is_none_or(|value| value == "1")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_or_explicit_opt_in_requires_lamp_rays_and_high_quality() {
        for (value, enabled) in [
            (None, true),
            (Some("1"), true),
            (Some("0"), false),
            (Some(""), false),
            (Some("true"), false),
            (Some(" 1"), false),
        ] {
            assert_eq!(requested(value.map(OsStr::new)), enabled);
        }
        for tier in [
            Tier::Baseline,
            Tier::Low,
            Tier::Medium,
            Tier::High,
            Tier::Top,
        ] {
            assert!(!supported(tier, false));
            assert_eq!(
                supported(tier, true),
                matches!(tier, Tier::High | Tier::Top)
            );
        }
    }
}
