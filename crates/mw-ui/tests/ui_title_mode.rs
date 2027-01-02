//! 新建页的游戏模式选择：点击切换、提示文字、重开重置、键盘聚焦与正交组合。
use mw_ui::EditionChoice;
use mw_ui::{
    Button, DrawCmd, DrawList, Key, PackSelection, Settings, Title, TitleAction, UiEvent,
    WorldProfileKind,
};

const SIZE: (f32, f32) = (640.0, 400.0);

fn at(list: &DrawList, label: &str) -> (f32, f32) {
    list.cmds
        .iter()
        .find_map(|c| match c {
            DrawCmd::Text { x, y, text, .. } if text == label => Some((*x, *y + 6.0)),
            _ => None,
        })
        .unwrap_or_else(|| panic!("缺少 {label}"))
}

fn click(t: &mut Title, label: &str) -> Vec<TitleAction> {
    let mut list = DrawList::default();
    t.draw(&mut list);
    let (x, y) = at(&list, label);
    t.event(&UiEvent::Move { x, y });
    t.event(&UiEvent::Press {
        button: Button::Left,
        shift: false,
    })
}

#[test]
fn create_page_picks_creative_mode_shows_note_and_resets() {
    let mut t = Title::new(SIZE, Settings::default(), false);
    t.event(&UiEvent::Key(Key::Enter));

    assert!(click(&mut t, "创造").is_empty());
    let mut list = DrawList::default();
    t.draw(&mut list);
    assert!(list.texts().any(|x| x.contains("无限物品、自由飞行")));
    assert_eq!(
        click(&mut t, "创建世界"),
        vec![TitleAction::CreateWorld {
            seed_text: String::new(),
            profile: WorldProfileKind::Stable,
            creative: true,
            flat: false,
            packs: PackSelection::default(),
            edition: EditionChoice::Full,
            gamerules: Default::default(),
            world_options: mw_ui::WorldOptionsSelection {
                mode: mw_ui::CreateModeChoice::Creative,
                ..Default::default()
            },
        }]
    );

    assert!(click(&mut t, "生存").is_empty());
    assert!(matches!(
        &click(&mut t, "创建世界")[..],
        [TitleAction::CreateWorld {
            creative: false,
            ..
        }]
    ));

    assert!(click(&mut t, "创造").is_empty());
    t.event(&UiEvent::Key(Key::Escape));
    t.event(&UiEvent::Key(Key::Enter));
    assert!(matches!(
        &click(&mut t, "创建世界")[..],
        [TitleAction::CreateWorld {
            creative: false,
            ..
        }]
    ));
}

#[test]
fn keyboard_toggles_creative_mode_on_sandbox_host() {
    let mut t = Title::new((520.0, 340.0), Settings::default(), false)
        .with_available_packs(PackSelection::sandbox_only());
    t.event(&UiEvent::Key(Key::Enter));
    // 焦点顺序：0=版本，1=模式，2=世界类型，3=地形，4=创建，5=返回；从 None 连续上移 4 次落到 1。
    for key in [
        Key::Up,
        Key::Up,
        Key::Up,
        Key::Up,
        Key::Enter,
        Key::Up,
        Key::Up,
        Key::Up,
    ] {
        assert!(t.event(&UiEvent::Key(key)).is_empty());
    }
    assert_eq!(
        t.event(&UiEvent::Key(Key::Enter)),
        vec![TitleAction::CreateWorld {
            seed_text: String::new(),
            profile: WorldProfileKind::Stable,
            creative: true,
            flat: false,
            packs: PackSelection::sandbox_only(),
            edition: EditionChoice::Full,
            gamerules: Default::default(),
            world_options: mw_ui::WorldOptionsSelection {
                mode: mw_ui::CreateModeChoice::Creative,
                ..Default::default()
            },
        }]
    );
}

#[test]
fn creative_mode_combines_with_superflat_and_expedition() {
    let mut t = Title::new(SIZE, Settings::default(), false);
    t.event(&UiEvent::Key(Key::Enter));
    click(&mut t, "创造");
    click(&mut t, "地形：普通");
    assert!(matches!(
        &click(&mut t, "创建世界")[..],
        [TitleAction::CreateWorld {
            profile: WorldProfileKind::Stable,
            creative: true,
            flat: true,
            ..
        }]
    ));

    click(&mut t, "稳定（单线程）");
    click(&mut t, "测试（区域并行）");
    assert!(matches!(
        &click(&mut t, "创建世界")[..],
        [TitleAction::CreateWorld {
            profile: WorldProfileKind::Expedition,
            creative: true,
            flat: false,
            ..
        }]
    ));
}

/// 版本默认完整版；切到轻量版后带上工厂，关掉工厂退回完整版。
#[test]
fn edition_defaults_to_full_and_light_keeps_the_factory() {
    use mw_ui::{Key, PackSelection, Settings, Title, TitleAction, UiEvent};
    let all = PackSelection {
        factory: true,
        vault: true,
        farm: true,
        husbandry: true,
        combat: true,
        naval: false,
    };
    let mut title = Title::new((640., 480.), Settings::default(), false).with_available_packs(all);
    title.event(&UiEvent::Key(Key::Enter));
    let press = |title: &mut Title, key| title.event(&UiEvent::Key(key));
    let made = |actions: Vec<TitleAction>| match &actions[..] {
        [TitleAction::CreateWorld { edition, packs, .. }] => (*edition, packs.factory),
        other => panic!("expected CreateWorld, got {other:?}"),
    };
    // 焦点 0 是版本，4 是工厂开关，9 是创建，10 是返回。
    let down = |title: &mut Title, times: usize| {
        for _ in 0..times {
            title.event(&UiEvent::Key(Key::Down));
        }
    };
    // None → 9（创建）起步，再两步到 0（版本）。
    down(&mut title, 3);
    press(&mut title, Key::Enter);
    down(&mut title, 9);
    assert_eq!(
        made(press(&mut title, Key::Enter)),
        (EditionChoice::Light, true)
    );
    // 9 → 4（工厂）。
    down(&mut title, 6);
    press(&mut title, Key::Enter);
    down(&mut title, 5);
    assert_eq!(
        made(press(&mut title, Key::Enter)),
        (EditionChoice::Full, false)
    );
}

#[test]
fn naval_pack_starts_off_and_toggles_on_with_factory() {
    let mut title =
        Title::new(SIZE, Settings::default(), false).with_available_packs(PackSelection {
            naval: true,
            ..PackSelection::default()
        });
    title.event(&UiEvent::Key(Key::Enter));
    assert!(matches!(
        &click(&mut title, "创建世界")[..],
        [TitleAction::CreateWorld { packs, .. }] if !packs.naval
    ));
    assert!(click(&mut title, "铁甲海战: 关闭").is_empty());
    assert!(matches!(
        &click(&mut title, "创建世界")[..],
        [TitleAction::CreateWorld { packs, .. }] if packs.naval && packs.factory
    ));
    assert!(click(&mut title, "工厂: 启用").is_empty());
    assert!(matches!(
        &click(&mut title, "创建世界")[..],
        [TitleAction::CreateWorld { packs, .. }] if !packs.naval && !packs.factory
    ));
}
