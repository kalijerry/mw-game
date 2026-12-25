//! 新建页的游戏模式选择：点击切换、提示文字、重开重置、键盘聚焦与正交组合。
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
    // 焦点顺序：0=模式，1=世界类型，2=地形，3=创建，4=返回；从 None 连续上移 4 次落到 0。
    for key in [
        Key::Up,
        Key::Up,
        Key::Up,
        Key::Up,
        Key::Enter,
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
