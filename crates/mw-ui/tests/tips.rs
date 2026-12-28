use mw_sandbox::builtin;
use mw_ui::settings::{Field, Settings};
use mw_ui::tips;
use std::sync::{Mutex, MutexGuard, PoisonError};

/// 高级提示是整个进程共用的开关：改它的用例要排队，并从关着开始。
fn tips_switch() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    let guard = LOCK.lock().unwrap_or_else(PoisonError::into_inner);
    tips::set_advanced(false);
    guard
}

#[test]
fn the_standard_name_always_shows_and_advanced_tips_add_the_rest() {
    let _switch = tips_switch();
    let (items, _) = builtin().unwrap();
    let id = items.id("dirt").unwrap();
    assert_eq!(tips::item_lines(&items, id)[1..], ["base:dirt"]);
    tips::set_advanced(true);
    let lines = tips::item_lines(&items, id);
    assert_eq!(lines[1], "base:dirt");
    assert!(lines[2].starts_with("类别："));
    assert!(lines[3].starts_with("堆叠上限："));
    tips::set_advanced(false);
}

#[test]
fn the_look_panel_and_advanced_tips_are_toggles_in_the_settings() {
    let mut s = Settings::default();
    assert!(s.look_panel && !s.advanced_tips);
    assert!(Settings::is_toggle(Field::LookPanel) && Settings::is_toggle(Field::AdvancedTips));
    s.toggle(Field::LookPanel);
    s.toggle(Field::AdvancedTips);
    assert!(!s.look_panel && s.advanced_tips);
    let again = Settings::from_json(&s.to_json()).unwrap();
    assert_eq!(again, s);
    // 旧的设置文件没有这两项，读出来用默认值。
    let old = Settings::from_json(r#"{"fov": 80.0}"#).unwrap();
    assert!(old.look_panel && !old.advanced_tips);
}

#[test]
fn the_look_card_draws_icon_and_lines_only_while_no_screen_is_open() {
    use mw_items::{PlayerInv, RecipeRegistry};
    use mw_ui::{Data, DrawList, LookCard, Ui};
    let (items, recipes) = builtin().unwrap();
    let data = Data {
        items: &items,
        recipes: &recipes,
    };
    let _: &RecipeRegistry = data.recipes;
    let mut player = PlayerInv::new();
    player.sync(&items);
    let mut ui = Ui::new((800., 600.), Settings::default());
    ui.set_look(Some(LookCard {
        icon: items.id("furnace"),
        lines: vec!["熔炉".into(), "base:furnace · 来源 base".into()],
    }));
    let mut out = DrawList::default();
    ui.draw(&data, &player, None, &mut out);
    let texts: Vec<&str> = out.texts().collect();
    assert!(texts.contains(&"熔炉") && texts.contains(&"base:furnace · 来源 base"));
    ui.open_inventory(false);
    let mut out = DrawList::default();
    ui.draw(&data, &player, None, &mut out);
    assert!(
        !out.texts().any(|t| t == "base:furnace · 来源 base"),
        "开着界面时不画信息卡"
    );
}

/// 窗口路径先画信息卡、再画常驻界面，卡片的皮肤贴图按清单最后的外观取。
/// 每种外观下，卡上的字都要和这张底图同色系的底色拉开对比。
#[test]
fn the_look_card_text_stays_readable_on_its_skin_in_every_look() {
    use mw_items::PlayerInv;
    use mw_ui::draw::{Color, DrawCmd};
    use mw_ui::settings::{UiBrightness, UiStyle};
    use mw_ui::{Data, DrawList, LookCard, Ui};
    fn luminance(c: Color) -> f32 {
        let channel = |v: u8| {
            let x = f32::from(v) / 255.0;
            if x <= 0.03928 {
                x / 12.92
            } else {
                ((x + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(c.0) + 0.7152 * channel(c.1) + 0.0722 * channel(c.2)
    }
    let (items, recipes) = builtin().unwrap();
    let data = Data {
        items: &items,
        recipes: &recipes,
    };
    let lines = ["草方块", "base:grass · 来源 base", "硬度 1"];
    for (style, brightness) in [
        (UiStyle::Modern, UiBrightness::Dark),
        (UiStyle::Modern, UiBrightness::Light),
        (UiStyle::Classic, UiBrightness::Dark),
        (UiStyle::Glass, UiBrightness::Dark),
    ] {
        let mut settings = Settings::default();
        settings.appearance.style = style;
        settings.appearance.brightness = brightness;
        let mut ui = Ui::new((800., 600.), settings);
        ui.set_look(Some(LookCard {
            icon: None,
            lines: lines.map(String::from).to_vec(),
        }));
        let mut out = DrawList::default();
        ui.draw_screen(&data, &PlayerInv::new(), None, &mut out);
        ui.draw_hud(&data, &PlayerInv::new(), (800., 600.), true, &mut out);
        let ground = luminance(out.look().tokens().surface_elevated);
        let mut seen = 0;
        for cmd in &out.cmds {
            let DrawCmd::Text { text, color, .. } = cmd else {
                continue;
            };
            if lines.contains(&text.as_str()) {
                let ink = luminance(*color);
                let ratio = (ink.max(ground) + 0.05) / (ink.min(ground) + 0.05);
                assert!(ratio >= 4.5, "{:?} {text}: {ratio:.2}", out.look());
                seen += 1;
            }
        }
        assert_eq!(seen, lines.len());
    }
}

#[test]
fn food_items_show_satiety_saturation_and_nutrition_groups() {
    let _switch = tips_switch();
    let (items, _) = builtin().unwrap();
    let berry = items.id("berry").expect("berry food item");
    let lines = tips::item_lines(&items, berry);
    assert!(
        lines
            .iter()
            .any(|l| l.contains("饱食 +") && l.contains("饱和 +")),
        "食物提示应含饱食与饱和: {lines:?}"
    );
    assert!(
        lines.iter().any(|l| l.starts_with("营养：")),
        "有营养分组的食物应显示营养行: {lines:?}"
    );
    let dirt = items.id("dirt").unwrap();
    let dirt_lines = tips::item_lines(&items, dirt);
    assert_eq!(
        dirt_lines.len(),
        2,
        "非食物不应追加饮食提示: {dirt_lines:?}"
    );
}
