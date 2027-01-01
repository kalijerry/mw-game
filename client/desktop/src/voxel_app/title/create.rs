//! 把新建页的选择翻译成要开的世界。

use super::super::shell::{seed_from_input, Launch};
use mw_play::WorldProfile;
use mw_ui::{EditionChoice, PackSelection, WorldProfileKind};

pub(super) type Scan = std::sync::mpsc::Receiver<Result<Vec<mw_ui::LandscapeChoice>, String>>;

/// 文件访问和地形校验放到后台。失败时保留最后一次完整目录，建档仍由宿主复核摘要。
pub(super) fn scan(title: &mut mw_ui::Title) -> Option<Scan> {
    let (tx, rx) = std::sync::mpsc::channel();
    match std::thread::Builder::new()
        .name("title-landscapes".into())
        .spawn(move || {
            let _ = tx.send(crate::world_options::landscape_choices(None));
        }) {
        Ok(_) => Some(rx),
        Err(e) => {
            scan_failure(title, &e.to_string());
            None
        }
    }
}

fn scan_failure(title: &mut mw_ui::Title, error: &str) {
    let msg = mw_ui::i18n::tr_args("desk.title.landscape_error", &[("error", error)]);
    title.push_toast(msg, mw_ui::NoticeLevel::Error);
}

impl super::TitleScene {
    pub(super) fn poll_landscapes(&mut self) {
        let Some(scan) = &self.landscapes else { return };
        match scan.try_recv() {
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            Err(e) => scan_failure(&mut self.title, &e.to_string()),
            Ok(Err(error)) => scan_failure(&mut self.title, &error),
            Ok(Ok(choices)) => self.title.set_landscapes(choices),
        }
        self.landscapes = None;
    }
}

/// 目录分配放到后台加载线程执行，避免首帧前阻塞。
pub(super) fn launch(
    seed_text: &str,
    profile: WorldProfileKind,
    creative: bool,
    flat: bool,
    packs: PackSelection,
    edition: EditionChoice,
    (gamerules, world_options): (mw_ui::GameruleSelection, mw_ui::WorldOptionsSelection),
) -> Result<Launch, String> {
    let seed = seed_from_input(seed_text)
        .ok_or_else(|| mw_ui::i18n::tr("desk.title.seed_out_of_range"))?;
    let preset = if world_options.landscape.is_some() {
        if profile == WorldProfileKind::Expedition || edition == EditionChoice::Sky {
            return Err(mw_ui::i18n::tr("ui.title.landscape_fixed"));
        }
        None
    } else {
        preset(profile, flat)
    };
    let profile = match profile {
        WorldProfileKind::Test => WorldProfile::test(),
        WorldProfileKind::Stable | WorldProfileKind::Expedition => WorldProfile::stable(),
    };
    Ok(Launch::Local {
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
        world_options: Some(Box::new(world_options)),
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

    #[test]
    fn ui_world_options_match_authority_codec() {
        let mut ui = mw_ui::WorldOptionsSelection::default();
        ui.set_hardcore(true);
        ui.bonus_chest = true;
        ui.preset = mw_ui::WorldPresetChoice::Flat;
        ui.flat_layers.adjust(1, -20);
        let text = ui.encode_text();
        let spec = mw_local_host::NewWorldSpec::new(0)
            .with_world_options_text(&text)
            .unwrap();
        let opts = spec.world_options.unwrap();
        assert!(opts.hardcore);
        assert!(opts.bonus_chest);
        assert_eq!(opts.effective_difficulty().word(), "hard");
        assert_eq!(
            opts.preset_string(),
            "flat:bedrock*1,stone*40,dirt*3,grass*1"
        );
    }
}
