//! 单独静音子页交互测试：入口、中文名、最近排序、搜索、试听、全部恢复与扩展声音。

use mw_items::PlayerInv;
use mw_ui::settings::audio::SoundChannel;
use mw_ui::{Button, DrawCmd, DrawList, Key, Settings, SoundCatalogItem, Ui, UiAction, UiEvent};

fn find_text(dl: &DrawList, target: &str) -> Option<(f32, f32)> {
    dl.cmds.iter().find_map(|c| match c {
        DrawCmd::Text { x, y, text, .. } if text == target => Some((*x, *y)),
        _ => None,
    })
}

fn find_all_text<'a>(dl: &'a DrawList, target: &str) -> Vec<(f32, f32)> {
    dl.cmds
        .iter()
        .filter_map(|c| match c {
            DrawCmd::Text { x, y, text, .. } if text == target => Some((*x, *y)),
            _ => None,
        })
        .collect()
}

fn click(
    ui: &mut Ui,
    data: &mw_ui::Data<'_>,
    player: &mut PlayerInv,
    x: f32,
    y: f32,
) -> Vec<UiAction> {
    ui.event(&UiEvent::Move { x, y }, data, player, None);
    let actions = ui.event(
        &UiEvent::Press {
            button: Button::Left,
            shift: false,
        },
        data,
        player,
        None,
    );
    ui.event(
        &UiEvent::Release {
            button: Button::Left,
        },
        data,
        player,
        None,
    );
    actions
}

fn open_mute_page(ui: &mut Ui, data: &mw_ui::Data<'_>, player: &mut PlayerInv) {
    ui.event(&UiEvent::Key(Key::Escape), data, player, None);
    let mut dl = DrawList::default();
    ui.draw(data, player, None, &mut dl);
    let (sx, sy) = find_text(&dl, "设置").expect("缺少设置按钮");
    click(ui, data, player, sx, sy + 8.0);

    let mut dl = DrawList::default();
    ui.draw(data, player, None, &mut dl);
    let (tx, ty) = find_text(&dl, "声音").expect("缺少声音页签");
    click(ui, data, player, tx, ty + 8.0);

    // 滚动到音频页底部确保“单独静音…”在视口内。
    ui.event(&UiEvent::Scroll(10), data, player, None);
    let mut dl = DrawList::default();
    ui.draw(data, player, None, &mut dl);
    let (mx, my) = find_text(&dl, "单独静音…").expect("缺少单独静音…按钮");
    click(ui, data, player, mx, my + 8.0);
    assert!(ui.sound_mute_open(), "应进入单独静音子页");
}

#[test]
fn sound_mute_subpage_orders_recent_searches_previews_mutes_and_resets() {
    let (items, recipes) = mw_sandbox::builtin().unwrap();
    let data = mw_ui::Data {
        items: &items,
        recipes: &recipes,
    };
    let mut player = PlayerInv::new();
    let mut settings = Settings::default();
    settings.audio.set_sound_muted("pack:dormant.hum", true);
    let mut ui = Ui::new((960.0, 720.0), settings);
    ui.set_sound_catalog(vec![
        SoundCatalogItem {
            id: "base:step.stone".into(),
            channel: SoundChannel::Movement,
            name: "脚步（石头）".into(),
        },
        SoundCatalogItem {
            id: "base:step.dirt".into(),
            channel: SoundChannel::Movement,
            name: "脚步（泥土）".into(),
        },
        SoundCatalogItem {
            id: "base:rain".into(),
            channel: SoundChannel::Ambient,
            name: "雨声".into(),
        },
    ]);
    ui.set_recent_sounds(vec![
        ("pack:drill.loop".into(), SoundChannel::Blocks),
        ("base:rain".into(), SoundChannel::Ambient),
    ]);
    ui.set_sound_mute_notice(Some("当前总音量为 0，无法试听".into()));

    open_mute_page(&mut ui, &data, &mut player);
    let mut dl = DrawList::default();
    ui.draw(&data, &player, None, &mut dl);

    // 最近听到的排最前（含扩展 ID），且显示中文名与未听过的已静音扩展 ID。
    let (_, drill_y) = find_text(&dl, "pack:drill.loop").expect("应列出听过的扩展声音");
    let (_, rain_y) = find_text(&dl, "雨声").expect("应显示雨声中文名");
    let (_, stone_y) = find_text(&dl, "脚步（石头）").expect("应显示脚步（石头）中文名");
    let (_, dormant_y) = find_text(&dl, "pack:dormant.hum").expect("应列出已静音扩展声音");
    assert!(drill_y < rain_y, "最近听到的扩展声音应排在雨声前");
    assert!(rain_y < stone_y, "最近听到的雨声应排在未听到的石头脚步前");
    assert!(dormant_y > rain_y);
    assert!(find_text(&dl, "当前总音量为 0，无法试听").is_some());

    // 点击“试听”发出 PreviewSound 且不误切静音、不混入额外点击音。
    let preview_btns = find_all_text(&dl, "试听");
    assert!(!preview_btns.is_empty());
    ui.take_sounds();
    let (px, py) = preview_btns[0];
    let actions = click(&mut ui, &data, &mut player, px, py + 6.0);
    assert_eq!(
        actions,
        vec![UiAction::PreviewSound {
            id: "pack:drill.loop".into(),
            channel: SoundChannel::Blocks,
        }]
    );
    assert!(ui.take_sounds().is_empty(), "试听时不应叠播界面点击音");

    // 点击雨声行静音，再验证按中文名和 ID 搜索。
    let (rx, ry) = find_text(&dl, "雨声").unwrap();
    let actions = click(&mut ui, &data, &mut player, rx + 20.0, ry + 6.0);
    assert!(matches!(
        actions.as_slice(),
        [UiAction::SettingsChanged(s)] if s.audio.is_sound_muted("base:rain")
    ));

    // 点击搜索框并输入 "stone" 按 ID 搜索。
    let (sx, sy) = find_text(&dl, "搜索中文名或 ID…").expect("缺少搜索框");
    click(&mut ui, &data, &mut player, sx + 10.0, sy + 6.0);
    assert!(ui.keys_typing());
    for ch in "stone".chars() {
        ui.event(&UiEvent::Char(ch), &data, &mut player, None);
    }
    let mut dl = DrawList::default();
    ui.draw(&data, &player, None, &mut dl);
    assert!(find_text(&dl, "脚步（石头）").is_some());
    assert!(find_text(&dl, "脚步（泥土）").is_none());

    // 第一次 Esc 清空搜索并退出输入态，仍在子页。
    ui.event(&UiEvent::Key(Key::Escape), &data, &mut player, None);
    assert!(ui.sound_mute_open());
    assert!(!ui.keys_typing());

    // 点击“全部恢复”清空所有静音（含 pack:dormant.hum 与 base:rain）。
    let mut dl = DrawList::default();
    ui.draw(&data, &player, None, &mut dl);
    let (ax, ay) = find_text(&dl, "全部恢复").expect("缺少全部恢复按钮");
    let actions = click(&mut ui, &data, &mut player, ax, ay + 6.0);
    assert!(matches!(
        actions.as_slice(),
        [UiAction::SettingsChanged(s)] if s.audio.muted_sounds.is_empty()
    ));

    // 第二次 Esc 退回设置页。
    ui.event(&UiEvent::Key(Key::Escape), &data, &mut player, None);
    assert!(!ui.sound_mute_open());
}
