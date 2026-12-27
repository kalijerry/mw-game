//! 吃酸的厂房工序都在四档（电气时代）以后：制酸要电，三档及以下吃酸会和供电互相卡住。

use super::PLANTS;

#[test]
fn no_plant_step_before_tier_four_drinks_acid() {
    for step in PLANTS.iter().flat_map(|p| p.steps) {
        if !step.fluids_in.iter().any(|(f, _)| f.ends_with("_acid")) {
            continue;
        }
        let tier = step
            .block
            .rsplit_once("_t")
            .and_then(|(_, t)| t.parse::<u8>().ok());
        assert!(
            tier.is_some_and(|t| t >= 4),
            "{} 在四档以前吃酸",
            step.block
        );
    }
}
