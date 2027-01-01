//! 用同一个标题对象加载空目录、内置地形和外置地形。只检查玩家可见的绘制与动作。

use mw_ui::{
    i18n, Button, DrawCmd, DrawList, Key, LandscapeChoice, LandscapeSelection, Settings, Title,
    TitleAction, UiEvent, WorldOptionsSelection, WorldPresetChoice,
};

fn entry(id: &str, name: &str, digest: u64) -> LandscapeChoice {
    LandscapeChoice {
        selection: LandscapeSelection {
            id: id.into(),
            digest,
        },
        name: name.into(),
        source: id.split_once(':').unwrap().0.into(),
        description: format!("沿海探索 · {name}"),
        available: true,
    }
}

fn grand() -> LandscapeChoice {
    entry("ranges:presets/grand", "山海大陆", 17)
}

fn bay() -> LandscapeChoice {
    entry("coast:presets/bay", "浅湾", 0x57ab)
}

fn title() -> Title {
    let mut title = Title::new((800., 600.), Settings::default(), false);
    title.event(&UiEvent::Key(Key::Enter));
    title
}

fn draw(t: &Title) -> DrawList {
    let mut list = DrawList::default();
    t.draw(&mut list);
    list
}

fn has(t: &Title, label: &str) -> bool {
    draw(t).texts().any(|text| text == label)
}

fn click(t: &mut Title, label: &str) -> Vec<TitleAction> {
    let (x, y) = draw(t)
        .cmds
        .iter()
        .rev()
        .find_map(|cmd| match cmd {
            DrawCmd::Text { x, y, text, .. } if text == label => Some((*x, y + 6.)),
            _ => None,
        })
        .unwrap_or_else(|| panic!("未找到按钮 {label}"));
    t.event(&UiEvent::Move { x, y });
    t.event(&UiEvent::Press {
        button: Button::Left,
        shift: false,
    })
}

fn request(t: &mut Title) -> WorldOptionsSelection {
    let mut actions = t.event(&UiEvent::Key(Key::Enter));
    assert_eq!(actions.len(), 1);
    let TitleAction::CreateWorld {
        world_options,
        flat,
        ..
    } = actions.remove(0)
    else {
        panic!("未生成建档请求");
    };
    assert_eq!(flat, world_options.preset == WorldPresetChoice::Flat);
    world_options
}

#[test]
fn no_pack_preserves_five_choices_and_legacy_encodings() {
    let mut t = title();
    t.set_landscapes(vec![]);
    assert!(request(&mut t).is_default());
    for preset in WorldPresetChoice::ALL {
        click(&mut t, "世界选项…");
        assert!(!has(&t, "地形包"));
        click(&mut t, &i18n::tr(preset.label_key()));
        t.event(&UiEvent::Key(Key::Escape));
        let opts = request(&mut t);
        assert_eq!(opts.preset, preset);
        assert!(opts.landscape.is_none());
        assert!(!opts.encode_text().contains("landscape"));
    }
}

#[test]
fn switching_catalogs_preserves_the_selected_id_and_digest_in_any_locale() {
    let mut t = title();
    t.set_landscapes(vec![grand()]);
    assert!(request(&mut t).is_default());
    click(&mut t, "地形 · 默认　更改…");
    assert!(!has(&t, "浅湾"));
    click(&mut t, "山海大陆");
    assert!(has(&t, "山海大陆  ·  来自 ranges"));
    assert!(has(&t, "翻越雪岭与石峰，沿河谷抵达冰川切开的深湾。"));
    assert_eq!(
        click(&mut t, "刷新地形包"),
        vec![TitleAction::ReloadLandscapes]
    );
    t.set_landscapes(vec![bay(), grand()]);
    i18n::with_override(i18n::build_localizer("en_us", &[]), || {
        assert!(has(&t, "Mountains and Seas"));
        t.event(&UiEvent::Key(Key::Escape));
        assert_eq!(request(&mut t).landscape, Some(grand().selection));
    });
    click(&mut t, "世界选项…");
    click(&mut t, "浅湾");
    assert!(has(&t, "沿海探索 · 浅湾"));
    t.set_landscapes(vec![grand(), bay()]);
    t.event(&UiEvent::Key(Key::Escape));
    let opts = request(&mut t);
    assert_eq!(opts.landscape, Some(bay().selection));
    assert!(opts
        .encode_text()
        .ends_with(";landscape=coast:presets/bay;landscape_digest=00000000000057ab"));
}

#[test]
fn removed_disabled_and_changed_entries_never_fall_back_by_index() {
    let mut t = title();
    t.set_landscapes(vec![bay(), grand()]);
    click(&mut t, "世界选项…");
    click(&mut t, "浅湾");
    t.event(&UiEvent::Key(Key::Escape));
    t.set_landscapes(vec![grand()]);
    assert!(has(&t, &i18n::tr("ui.title.landscape_missing")));
    assert!(click(&mut t, "创建世界").is_empty());
    assert!(t.event(&UiEvent::Key(Key::Enter)).is_empty());
    t.set_landscapes(vec![]);
    assert!(has(&t, &i18n::tr("ui.title.landscape_missing")));
    assert!(t.event(&UiEvent::Key(Key::Enter)).is_empty());

    let mut changed = bay();
    changed.available = false;
    t.set_landscapes(vec![grand(), changed.clone()]);
    click(&mut t, "世界选项…");
    click(&mut t, "浅湾");
    t.event(&UiEvent::Key(Key::Escape));
    assert!(t.event(&UiEvent::Key(Key::Enter)).is_empty());

    changed.available = true;
    changed.selection.digest += 1;
    t.set_landscapes(vec![changed.clone()]);
    assert!(has(&t, &i18n::tr("ui.title.landscape_changed")));
    assert!(t.event(&UiEvent::Key(Key::Enter)).is_empty());
    click(&mut t, "世界选项…");
    click(&mut t, "浅湾");
    t.event(&UiEvent::Key(Key::Escape));
    assert_eq!(request(&mut t).landscape, Some(changed.selection));
}

#[test]
fn fixed_worlds_do_not_silently_replace_the_selected_terrain() {
    let mut t = title();
    t.set_landscapes(vec![grand()]);
    click(&mut t, "世界选项…");
    click(&mut t, "超平坦");
    click(&mut t, "地形包");
    t.event(&UiEvent::Key(Key::Escape));
    assert_eq!(request(&mut t).landscape, Some(grand().selection));
    for (other, restore) in [("废城探险", "稳定（单线程）"), ("空岛版", "完整版")]
    {
        click(&mut t, other);
        assert!(has(&t, &i18n::tr("ui.title.landscape_fixed")));
        assert!(click(&mut t, "创建世界").is_empty());
        click(&mut t, restore);
        assert_eq!(request(&mut t).landscape, Some(grand().selection));
    }
    click(&mut t, "世界选项…");
    click(&mut t, "超平坦");
    t.event(&UiEvent::Key(Key::Escape));
    let flat = request(&mut t);
    assert_eq!(flat.preset, WorldPresetChoice::Flat);
    assert!(flat.landscape.is_none());
}

#[test]
fn paging_and_keys_reach_presets_beyond_the_first_row() {
    let mut t = title();
    let last = entry("coast:presets/isles", "列岛", 8);
    let mut disabled = bay();
    disabled.available = false;
    t.set_landscapes(vec![grand(), disabled, last.clone()]);
    click(&mut t, "世界选项…");
    click(&mut t, ">");
    click(&mut t, "列岛");
    t.event(&UiEvent::Key(Key::Escape));
    assert_eq!(request(&mut t).landscape, Some(last.selection));
    click(&mut t, "世界选项…");
    t.event(&UiEvent::Key(Key::Left));
    assert!(has(&t, "山海大陆"));
    t.event(&UiEvent::Key(Key::Escape));
    assert_eq!(request(&mut t).landscape, Some(grand().selection));
}
