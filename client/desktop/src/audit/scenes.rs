//! 场景清单：先世界与背包，再逐个方块，再昼夜。

use super::{blocks::BlockSet, Audit};
use crate::survival::Mode;
use mw_player::FrameInput;
use mw_ui::{Key, Screen};

pub(super) fn all(a: &mut Audit) -> Result<(), String> {
    a.set_hour(12.);
    let only = std::env::var("MW_AUDIT_ONLY").unwrap_or_default();
    match only.as_str() {
        "casting" => return super::casting::scene(a),
        #[cfg(feature = "factory")]
        "hall" => return super::hall::scene(a),
        #[cfg(feature = "factory")]
        "process_sample" => return super::process_sample::scene(a),
        "beyond" => return super::beyond::scene(a),
        "parts" => return super::parts::scene(a),
        "blocks" => return a.usable_blocks(BlockSet::All),
        #[cfg(feature = "factory")]
        "chain" => return super::chain::scene(a),
        "blocks-a" | "blocks-b" => {
            // 独立运行时也从空手生存模式开始，先让界面完成第一次排版。
            a.mode(Mode::Survival)?;
            a.clear()?;
            let (title, set) = if only == "blocks-a" {
                ("上", BlockSet::First)
            } else {
                ("下", BlockSet::Second)
            };
            a.lines.push(format!("## 可交互方块（{title}）"));
            a.shot(&format!("before-{only}"))?;
            return a.usable_blocks(set);
        }
        _ => {}
    }
    a.lines.push("## 世界与界面".into());
    a.shot("01-world-day")?;
    inventory(a)?;
    looks(a)?;
    super::casting::scene(a)?;
    a.lines.push("## 放置".into());
    a.placement()?;
    if only != "world" {
        a.lines.push("## 可交互方块".into());
        a.usable_blocks(BlockSet::All)?;
    }
    super::parts::scene(a)?;
    a.lines.push("## 昼夜".into());
    if std::env::var_os("MW_AUDIT_SWEEP").is_some() {
        for h in 0..24 {
            a.set_hour(h as f32);
            a.shot(&format!("sweep-{h:02}"))?;
        }
    }
    for (name, hours) in [
        ("dusk", 18.5),
        ("night", 23.5),
        ("dawn", 5.5),
        ("noon", 12.),
    ] {
        a.set_hour(hours);
        a.shot(&format!("clock-{name}"))?;
    }
    Ok(())
}

/// 生存背包带物品（看图标和数量）、创造物品栏、快捷栏。
fn looks(a: &mut Audit) -> Result<(), String> {
    a.mode(Mode::Survival)?;
    a.clear()?;
    for (k, n) in [
        ("stone", 64),
        ("plank", 40),
        ("iron_ingot", 12),
        ("coal", 8),
        ("workbench", 1),
        ("furnace", 1),
        ("press", 2),
        ("chest", 3),
        ("generator", 1),
    ] {
        if let Err(e) = a.give(k, n) {
            a.fail(&format!("给不出物品 {k}（{e}）"));
        }
    }
    a.shot("03-survival-hotbar")?;
    a.press(Key::Inventory);
    a.shot("04-survival-inventory-items")?;
    a.press(Key::Escape);
    a.mode(Mode::Creative)?;
    a.press(Key::Inventory);
    a.shot("05-creative-palette")?;
    let open = matches!(a.vui.ui.ui.screen, Screen::Creative(_));
    a.check(open, "创造模式按 E 打开创造物品栏");
    a.press(Key::Escape);
    a.mode(Mode::Survival)?;
    a.shot("06-hotbar")?;
    Ok(())
}

fn inventory(a: &mut Audit) -> Result<(), String> {
    a.press(Key::Inventory);
    a.frame(&FrameInput::default());
    a.shot("02-inventory")?;
    let opened = !matches!(a.vui.ui.ui.screen, Screen::Hud);
    a.check(opened, "按 E 打开背包/创造物品栏");
    a.press(Key::Escape);
    a.idle(2);
    Ok(())
}
