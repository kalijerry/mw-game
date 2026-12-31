//! `MW_QUALITY=water=off,shadows=low`：在预设档上单独改几项画质再拍，验收取证时逐项对照。
//! 项名见 `mw_graphics::caps` 里各项的 `key`，级别是 off、low、medium、high、top。

use mw_graphics::caps::{Item, Level, Request};
use mw_graphics::voxel::pack::Tier;
use mw_graphics::Renderer;

const LEVELS: [&str; 6] = ["off", "low", "medium", "high", "top", "cinema"];

/// 装好环境变量要的单项；没设时什么都不做，画面与原来相同。要在装好着色器包之后调用。
pub(super) fn apply(gpu: &mut Renderer, tier: Tier) -> Result<(), String> {
    let Ok(text) = std::env::var("MW_QUALITY") else {
        return Ok(());
    };
    let request = parse(&text, tier)?;
    gpu.set_quality_request(Some(request));
    let changed = gpu.apply_scene_quality()?;
    eprintln!("MW_QUALITY {text}: pipelines rebuilt {changed}");
    Ok(())
}

fn parse(text: &str, tier: Tier) -> Result<Request, String> {
    let pairs = text.split(',').filter(|s| !s.is_empty());
    pairs
        .into_iter()
        .try_fold(Request::preset(tier), |r, pair| {
            let bad = || format!("MW_QUALITY: bad entry {pair}");
            let (key, level) = pair.split_once('=').ok_or_else(bad)?;
            let item = Item::ALL.into_iter().find(|i| i.spec().key == key);
            let at = LEVELS.iter().position(|l| *l == level).ok_or_else(bad)?;
            Ok(r.with(item.ok_or_else(bad)?, Level::ALL[at]))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_named_items_move() {
        let got = parse("water=off,shadows=low", Tier::High).unwrap();
        let want = Request::preset(Tier::High)
            .with(Item::Water, Level::Off)
            .with(Item::Shadows, Level::Low);
        assert_eq!(got, want);
        assert_eq!(parse("", Tier::Top).unwrap(), Request::preset(Tier::Top));
        assert!(parse("water=none", Tier::Top).is_err());
        assert!(parse("fog=off", Tier::Top).is_err());
    }
}
