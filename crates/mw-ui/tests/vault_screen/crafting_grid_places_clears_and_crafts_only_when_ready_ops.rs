//! 从 `vault_screen` 拆出：`crafting_grid_places_clears_and_crafts_only_when_ready`、`fluid_cells_use_distinct_colors_and_disk_bar_changes_by_threshold`。

use super::*;

#[test]
fn crafting_grid_places_clears_and_crafts_only_when_ready() {
    use mw_ui::VaultPreview;
    let mut s = screen();
    // 没选物品时点合成格什么也不做。
    let c0 = s.craft_cell_rect(0);
    assert!(press_at(&mut s, c0, Button::Left, false).is_empty());
    // 中键选铁锭（第 0 格），左键放进合成格 0 和 4。
    let n0 = s.cell_rect(0);
    assert!(press_at(&mut s, n0, Button::Middle, false).is_empty());
    assert_eq!(s.ghost(), Some(1));
    let a = press_at(&mut s, c0, Button::Left, false);
    assert_eq!(a, vec![UiAction::VaultPattern(s.pattern())]);
    let c4 = s.craft_cell_rect(4);
    press_at(&mut s, c4, Button::Left, false);
    assert_eq!(s.pattern()[0], Some(1));
    assert_eq!(s.pattern()[4], Some(1));
    // 重复放同一物品不产生动作。
    assert!(press_at(&mut s, c4, Button::Left, false).is_empty());
    // 流体不能选。
    let fluid = s.cell_rect(2);
    press_at(&mut s, fluid, Button::Middle, false);
    assert_eq!(s.ghost(), Some(1));
    // 预览没给或材料不足时点成品无效；够了才制作。
    let res = s.result_rect();
    assert!(press_at(&mut s, res, Button::Left, false).is_empty());
    s.set_preview(Some(VaultPreview {
        item: 9,
        count: 2,
        ready: false,
    }));
    assert!(press_at(&mut s, res, Button::Left, false).is_empty());
    s.set_preview(Some(VaultPreview {
        item: 9,
        count: 2,
        ready: true,
    }));
    let pattern = s.pattern();
    assert_eq!(
        press_at(&mut s, res, Button::Left, true),
        vec![UiAction::VaultCraft { pattern, all: true }]
    );
    // 右键清格会作废预览；清空按钮清全部。
    let a = press_at(&mut s, c0, Button::Right, false);
    assert!(matches!(a[..], [UiAction::VaultPattern(_)]));
    assert_eq!(s.pattern()[0], None);
    let clear = s.clear_rect();
    press_at(&mut s, clear, Button::Left, false);
    assert_eq!(s.pattern(), [None; 9]);
    assert_eq!(s.ghost(), None);
}

#[test]
fn fluid_cells_use_distinct_colors_and_disk_bar_changes_by_threshold() {
    use mw_ui::{DrawCmd, VaultDisks};
    use std::collections::HashMap;
    let mut s = VaultScreen::new(
        (800.0, 600.0),
        vec![
            VaultRow {
                key: 10,
                fluid: true,
                name: "水".into(),
                count: 2_000,
                craftable: false,
            },
            VaultRow {
                key: 11,
                fluid: true,
                name: "原油".into(),
                count: 500,
                craftable: false,
            },
        ],
        PlayerInv::new().inv.len(),
    );
    s.set_fluid_keys(HashMap::from([
        (10, "water".into()),
        (11, "crude_oil".into()),
    ]));
    s.set_disks(VaultDisks {
        disks: 1,
        used: 900,
        cap: 1_000,
        kinds: 2,
        kinds_cap: 10,
    });
    let mut out = DrawList::default();
    out.set_look(mw_ui::skin::Look::Dark);
    s.draw(&ItemRegistry::default(), &PlayerInv::new(), &mut out);
    let c0 = s.cell_rect(0);
    let c1 = s.cell_rect(1);
    let color_in = |r: Rect| {
        out.cmds.iter().find_map(|c| match c {
            DrawCmd::FillRounded { rect, color, .. }
                if rect.x > r.x && rect.right() < r.right() && rect.h > 10.0 =>
            {
                Some(*color)
            }
            _ => None,
        })
    };
    let col0 = color_in(c0).expect("water fluid fill");
    let col1 = color_in(c1).expect("crude oil fluid fill");
    assert_ne!(
        col0, col1,
        "distinct fluid keys must render distinct colors"
    );
    assert!(out.cmds.iter().any(|c| matches!(
        c,
        DrawCmd::Fill { color, .. } if *color == mw_ui::skin::Look::Dark.tokens().func_power.fg
    )));
}
