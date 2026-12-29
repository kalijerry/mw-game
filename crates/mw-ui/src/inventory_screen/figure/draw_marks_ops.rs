//! 从 `figure` 拆出：`draw_marks`、`draw_hint`。

use super::*;

/// 空装备槽里画 1.5px 线性语义图标轮廓，保持明暗槽对比清晰。
pub(in super::super) fn draw_marks(
    out: &mut DrawList,
    panel: &SlotPanel,
    stack_at: &dyn Fn(Target) -> Option<ItemStack>,
) {
    let ghost = match out.look {
        Look::Raw | Look::Dark | Look::Glass | Look::HighContrast => GHOST_DARK,
        Look::Classic | Look::Light => GHOST_LIGHT,
    };
    for &(r, t) in &panel.slots {
        if equipment(t).is_none() || stack_at(t).is_some() {
            continue;
        }
        match t.region {
            // 背带：斜挎带与金属扣。
            Region::Upgrade if t.index < STRAP_SLOTS => {
                out.polyline(
                    vec![[r.x + 9.0, r.y + 27.0], [r.x + 27.0, r.y + 9.0]],
                    ghost,
                    1.5,
                    false,
                );
                stroke_box(out, r, ghost, 14.0, 14.0, 8.0, 8.0);
            }
            // 增容核：芯片外框与引脚。
            Region::Upgrade => {
                stroke_box(out, r, ghost, 12.0, 12.0, 12.0, 12.0);
                for at in [14.0, 20.0] {
                    stroke_bar(out, r, ghost, at, 8.5, 1.5, 3.5);
                    stroke_bar(out, r, ghost, at, 24.0, 1.5, 3.5);
                    stroke_bar(out, r, ghost, 8.5, at, 3.5, 1.5);
                    stroke_bar(out, r, ghost, 24.0, at, 3.5, 1.5);
                }
            }
            // 饰品：戒环与宝石。
            Region::Trinket => {
                out.arc(
                    [r.x + 18.0, r.y + 20.0],
                    7.0,
                    0.0,
                    std::f32::consts::TAU,
                    ghost,
                    1.5,
                );
                stroke_box(out, r, ghost, 14.5, 8.0, 7.0, 5.0);
            }
            // 护甲：头盔、胸甲、护腿、靴子线性剪影。
            Region::Armor => match t.index {
                0 => {
                    stroke_box(out, r, ghost, 9.0, 10.0, 18.0, 13.0);
                    stroke_bar(out, r, ghost, 9.0, 16.0, 18.0, 1.5);
                    stroke_bar(out, r, ghost, 9.0, 23.0, 5.0, 4.0);
                    stroke_bar(out, r, ghost, 22.0, 23.0, 5.0, 4.0);
                }
                1 => {
                    stroke_box(out, r, ghost, 11.0, 11.0, 14.0, 16.0);
                    stroke_box(out, r, ghost, 6.5, 9.0, 5.5, 7.0);
                    stroke_box(out, r, ghost, 24.0, 9.0, 5.5, 7.0);
                }
                2 => {
                    stroke_box(out, r, ghost, 10.0, 9.0, 16.0, 6.0);
                    stroke_box(out, r, ghost, 10.0, 15.0, 6.5, 12.0);
                    stroke_box(out, r, ghost, 19.5, 15.0, 6.5, 12.0);
                }
                _ => {
                    stroke_box(out, r, ghost, 9.0, 10.0, 6.0, 12.0);
                    stroke_box(out, r, ghost, 7.0, 21.0, 8.0, 6.0);
                    stroke_box(out, r, ghost, 21.0, 10.0, 6.0, 12.0);
                    stroke_box(out, r, ghost, 21.0, 21.0, 8.0, 6.0);
                }
            },
            // 收纳包：提手与包身。
            Region::Back => {
                stroke_box(out, r, ghost, 14.0, 8.0, 8.0, 4.0);
                stroke_box(out, r, ghost, 10.0, 12.0, 16.0, 16.0);
                stroke_bar(out, r, ghost, 10.0, 18.0, 16.0, 1.5);
            }
            // 副手：盾形。
            _ => {
                out.polyline(
                    vec![
                        [r.x + 10.0, r.y + 9.0],
                        [r.x + 26.0, r.y + 9.0],
                        [r.x + 26.0, r.y + 20.0],
                        [r.x + 18.0, r.y + 27.5],
                        [r.x + 10.0, r.y + 20.0],
                    ],
                    ghost,
                    1.5,
                    true,
                );
                stroke_bar(out, r, ghost, 17.25, 11.0, 1.5, 13.0);
            }
        }
    }
}

/// 指针停在空装备槽上时的说明。
pub(in super::super) fn draw_hint(
    out: &mut DrawList,
    panel: &SlotPanel,
    stack_at: &dyn Fn(Target) -> Option<ItemStack>,
    screen: (f32, f32),
) {
    let Some(t) = panel.hit().filter(|&t| stack_at(t).is_none()) else {
        return;
    };
    if let Some(key) = equipment(t) {
        let (x, y) = panel.pointer;
        widgets::tooltip(out, &crate::i18n::tr(key), x, y, screen);
    }
}
