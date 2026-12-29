//! 新建页「世界选项…」子面板交互与编码契约测试。

use mw_ui::{
    Button, CreateModeChoice, DifficultyChoice, DrawCmd, DrawList, Key, Settings, Title,
    TitleAction, UiEvent, WorldOptionsSelection, WorldPresetChoice,
};

const SIZE: (f32, f32) = (640.0, 480.0);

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
fn options_modal_configures_mode_difficulty_hardcore_bonus_and_presets() {
    let mut t = Title::new(SIZE, Settings::default(), false);
    t.event(&UiEvent::Key(Key::Enter));
    assert!(click(&mut t, "世界选项…").is_empty());

    click(&mut t, "冒险");
    click(&mut t, "简单");
    click(&mut t, "生成奖励箱");
    click(&mut t, "大群系");
    t.event(&UiEvent::Key(Key::Escape));

    let actions = click(&mut t, "创建世界");
    let [TitleAction::CreateWorld {
        world_options,
        creative,
        flat,
        ..
    }] = &actions[..]
    else {
        panic!("expected CreateWorld");
    };
    assert!(!creative);
    assert!(!flat);
    assert_eq!(world_options.mode, CreateModeChoice::Adventure);
    assert_eq!(world_options.difficulty, DifficultyChoice::Easy);
    assert!(world_options.bonus_chest);
    assert_eq!(world_options.preset, WorldPresetChoice::LargeBiomes);
    assert!(!world_options.hardcore);
}

#[test]
fn hardcore_locks_difficulty_and_mode_and_flat_layers_clamp_safely() {
    let mut opts = WorldOptionsSelection::default();
    opts.set_mode(CreateModeChoice::Spectator);
    opts.set_difficulty(DifficultyChoice::Peaceful);
    opts.set_hardcore(true);
    assert_eq!(opts.difficulty, DifficultyChoice::Hard);
    assert_eq!(opts.mode, CreateModeChoice::Survival);
    opts.set_difficulty(DifficultyChoice::Easy);
    opts.set_mode(CreateModeChoice::Creative);
    assert_eq!(opts.difficulty, DifficultyChoice::Hard);
    assert_eq!(opts.mode, CreateModeChoice::Survival);

    opts.flat_layers.adjust(1, 500);
    assert!(opts.flat_layers.total() <= 256);
    opts.flat_layers.adjust(0, -50);
    assert_eq!(opts.flat_layers.bedrock, 1);
    assert!(opts
        .encode_text()
        .contains("difficulty=hard;hardcore=1;mode=survival;"));
}

#[test]
fn options_modal_syncs_superflat_back_to_create_page_and_resets() {
    let mut t = Title::new(SIZE, Settings::default(), false);
    t.event(&UiEvent::Key(Key::Enter));
    click(&mut t, "世界选项…");
    click(&mut t, "超平坦");
    click(&mut t, "极限硬核（单命且锁定困难）");
    t.event(&UiEvent::Key(Key::Escape));

    let actions = click(&mut t, "创建世界");
    let [TitleAction::CreateWorld {
        flat,
        world_options,
        ..
    }] = &actions[..]
    else {
        panic!("expected CreateWorld");
    };
    assert!(*flat);
    assert!(world_options.hardcore);
    assert_eq!(world_options.preset, WorldPresetChoice::Flat);

    t.event(&UiEvent::Key(Key::Escape));
    t.event(&UiEvent::Key(Key::Enter));
    let actions = click(&mut t, "创建世界");
    let [TitleAction::CreateWorld {
        flat,
        world_options,
        ..
    }] = &actions[..]
    else {
        panic!("expected CreateWorld");
    };
    assert!(!*flat);
    assert!(world_options.is_default());
}
