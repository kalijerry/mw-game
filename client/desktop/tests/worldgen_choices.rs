//! 从实际地形包目录经过标题菜单和建档编码，直至本地权威宿主的请求。

use mw_desktop::world_options::{landscape_choices, with_world_options};
use mw_local_host::NewWorldSpec;
use mw_ui::{Button, DrawCmd, DrawList, Key, Settings, Title, TitleAction, UiEvent};
use std::path::Path;

fn click(title: &mut Title, label: &str) {
    let mut draw = DrawList::default();
    title.draw(&mut draw);
    let (x, y) = draw
        .cmds
        .iter()
        .rev()
        .find_map(|cmd| match cmd {
            DrawCmd::Text { x, y, text, .. } if text == label => Some((*x, y + 6.)),
            _ => None,
        })
        .unwrap_or_else(|| panic!("缺少 {label}"));
    title.event(&UiEvent::Move { x, y });
    title.event(&UiEvent::Press {
        button: Button::Left,
        shift: false,
    });
}

#[test]
fn external_directory_updates_the_same_client_and_authority_request() {
    let empty = tempfile::tempdir().unwrap();
    let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/worldgen");
    let mut title = Title::new((800., 600.), Settings::default(), false);
    title.event(&UiEvent::Key(Key::Enter));
    title.set_landscapes(vec![]);
    let actions = title.event(&UiEvent::Key(Key::Enter));
    let [TitleAction::CreateWorld { world_options, .. }] = &actions[..] else {
        panic!("缺少默认建档请求");
    };
    assert!(world_options.is_default());
    let builtin = landscape_choices(Some(empty.path())).unwrap();
    assert_eq!(builtin.len(), 3);
    assert_eq!(builtin[0].name, "山海大陆");
    title.set_landscapes(builtin.clone());
    click(&mut title, "世界选项…");
    click(&mut title, "山海大陆");
    title.event(&UiEvent::Key(Key::Escape));
    let actions = title.event(&UiEvent::Key(Key::Enter));
    let [TitleAction::CreateWorld { world_options, .. }] = &actions[..] else {
        panic!("缺少内置地形请求");
    };
    let spec = with_world_options(NewWorldSpec::new(37), None, Some(world_options)).unwrap();
    assert_eq!(spec.preset, "ranges:presets/grand");
    for (index, choice) in builtin.iter().enumerate().skip(1) {
        click(&mut title, "世界选项…");
        if index == 2 {
            click(&mut title, ">");
        }
        click(&mut title, &choice.name);
        title.event(&UiEvent::Key(Key::Escape));
        let actions = title.event(&UiEvent::Key(Key::Enter));
        let [TitleAction::CreateWorld { world_options, .. }] = &actions[..] else {
            panic!("缺少地表模式建档请求");
        };
        let spec = with_world_options(NewWorldSpec::new(37), None, Some(world_options)).unwrap();
        assert_eq!(spec.preset, choice.selection.id);
        let selected = spec.world_options.unwrap().landscape.unwrap();
        assert_eq!(selected.id, choice.selection.id);
        assert_eq!(selected.digest, choice.selection.digest);
    }
    let both = landscape_choices(Some(&example)).unwrap();
    assert_eq!(both.len(), 4);
    assert_eq!(both[3].source, "tide");
    let digest = both[3].selection.digest;
    title.set_landscapes(both);
    click(&mut title, "世界选项…");
    click(&mut title, "潮汐石林");
    title.event(&UiEvent::Key(Key::Escape));
    let actions = title.event(&UiEvent::Key(Key::Enter));
    let [TitleAction::CreateWorld {
        world_options,
        flat,
        ..
    }] = &actions[..]
    else {
        panic!("缺少样例包请求");
    };
    assert!(!flat);
    let spec = NewWorldSpec::new(37);
    let opts = Some(world_options);
    let req = with_world_options(spec.clone(), Some(mw_play::FLAT_PRESET), opts).unwrap();
    assert_eq!(req.preset, "tide:presets/bay");
    let selected = req.world_options.unwrap().landscape.unwrap();
    assert_eq!(selected.id, req.preset);
    assert_eq!(selected.digest, digest);
    assert!(with_world_options(spec.clone(), Some("fixed_map"), opts).is_err());
    let sky = NewWorldSpec {
        edition: mw_play::Edition::Sky,
        ..spec
    };
    assert!(with_world_options(sky, None, opts).is_err());
    title.set_landscapes(builtin);
    assert!(title.event(&UiEvent::Key(Key::Enter)).is_empty());
}
