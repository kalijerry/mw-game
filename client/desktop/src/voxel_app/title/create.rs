//! 把新建页的选择翻译成要开的世界。

use super::super::shell::{seed_from_input, Launch};
use mw_play::WorldProfile;
use mw_ui::{EditionChoice, PackSelection, WorldProfileKind};

/// 种子超出范围时返回 `None`。目录分配放到后台加载线程执行，避免首帧前阻塞。
pub(super) fn launch(
    seed_text: &str,
    profile: WorldProfileKind,
    creative: bool,
    flat: bool,
    packs: PackSelection,
    edition: EditionChoice,
    gamerules: mw_ui::GameruleSelection,
) -> Option<Launch> {
    let seed = seed_from_input(seed_text)?;
    let preset = preset(profile, flat);
    let profile = match profile {
        WorldProfileKind::Test => WorldProfile::test(),
        WorldProfileKind::Stable | WorldProfileKind::Expedition => WorldProfile::stable(),
    };
    Some(Launch::Local {
        dir: None,
        seed,
        profile,
        creative,
        packs: Some(packs),
        edition: match edition {
            EditionChoice::Full => mw_play::Edition::Full,
            EditionChoice::Light => mw_play::Edition::Light,
            EditionChoice::Sky => mw_play::Edition::Sky,
        },
        is_new: true,
        preset,
        gamerules: Some(Box::new(gamerules)),
    })
}

fn preset(profile: WorldProfileKind, flat: bool) -> Option<&'static str> {
    // 固定地图随工厂内容编译，纯底座构建里没有这个预设。
    #[cfg(feature = "factory")]
    if profile == WorldProfileKind::Expedition {
        return Some(mw_play::EXPEDITION_PRESET);
    }
    (flat && profile != WorldProfileKind::Expedition).then_some(mw_play::FLAT_PRESET)
}

#[cfg(test)]
mod tests {
    #[test]
    fn ui_gamerule_specs_match_authority_registry() {
        let ui = mw_ui::GameruleSelection::default();
        let text = ui.encode_text();
        let spec = mw_local_host::NewWorldSpec::new(0)
            .with_gamerules_text(&text)
            .unwrap();
        let rules = spec.gamerules.unwrap();
        assert_eq!(rules.encode_text(), text);
    }
}
