//! 内置最高档独立切换额外灯的着色器路径。
use super::Tier;

const DISABLED: &str = "const LIGHT_BUDGET = false;";
const ENABLED: &str = "const LIGHT_BUDGET = true;";

pub(super) fn source(tier: Tier, source: &str) -> String {
    let enabled = std::env::var_os("MW_LIGHT_BUDGET").is_some_and(|value| value == "1");
    select_source(tier, source, enabled)
}

fn select_source(tier: Tier, source: &str, enabled: bool) -> String {
    if tier == Tier::Top && enabled {
        return source.replacen(DISABLED, ENABLED, 1);
    }
    source.to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voxel::pack::{
        BUILTIN, BUILTIN_HIGH, BUILTIN_LOW, BUILTIN_MEDIUM, BUILTIN_TOP, ShaderPack,
    };

    #[test]
    fn light_budget_requires_opt_in_and_the_top_tier() {
        for (tier, source) in [
            (Tier::Baseline, BUILTIN),
            (Tier::Low, BUILTIN_LOW),
            (Tier::Medium, BUILTIN_MEDIUM),
            (Tier::High, BUILTIN_HIGH),
            (Tier::Top, BUILTIN_TOP),
        ] {
            assert_eq!(select_source(tier, source, false), source);
            let enabled = select_source(tier, source, true);
            if tier == Tier::Top {
                assert_eq!(source.matches(DISABLED).count(), 1);
                assert_eq!(enabled.matches(ENABLED).count(), 1);
                assert_eq!(enabled.replace(ENABLED, DISABLED), source);
                let pack = ShaderPack {
                    source: enabled,
                    ..ShaderPack::builtin_top()
                };
                for dual in [false, true] {
                    crate::shader_check::validate(&pack.compiled(dual)).unwrap();
                }
            } else {
                assert_eq!(enabled, source);
            }
        }
    }
}
