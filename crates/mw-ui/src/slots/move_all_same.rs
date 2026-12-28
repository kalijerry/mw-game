//! 从 `slots` 拆出：`move_all_same`、`press`。

use super::*;
use crate::slot_ops::{record_palette, PALETTE_FILL};

impl SlotPanel {
    /// Shift+双击：把同一区域里与被点格相同的物品全部快速转移。
    pub(super) fn move_all_same(
        slots: &[(Rect, Target)],
        reg: &ItemRegistry,
        ctx: &mut dyn Containers,
        t: Target,
        ops: &mut Vec<SlotOp>,
    ) {
        let Some(item) = ctx.parts(t.region).and_then(|(inv, _)| inv.get(t.index)) else {
            return;
        };
        let same: Vec<Target> = slots
            .iter()
            .map(|&(_, s)| s)
            .filter(|s| s.region == t.region)
            .filter(|s| {
                ctx.parts(s.region)
                    .and_then(|(inv, _)| inv.get(s.index))
                    .is_some_and(|x| x.same_kind(&item))
            })
            .collect();
        for s in same {
            let count = held_count(ctx, s);
            ctx.quick_move(reg, s);
            record_n(ops, s, KIND_QUICK, 0, 0, count);
        }
        ctx.changed();
    }

    pub(super) fn press(
        &mut self,
        button: Button,
        shift: bool,
        reg: &ItemRegistry,
        ctx: &mut dyn Containers,
        out: &mut Vec<SlotEvent>,
    ) {
        let Some(t) = self.hit() else {
            match (button, ctx.cursor().0) {
                (Button::Middle, _) => {
                    record_n(
                        &mut self.ops,
                        Target {
                            region: Region::Player,
                            index: 0,
                        },
                        KIND_SORT,
                        0,
                        0,
                        0,
                    );
                    self.sounds.push(UiSound::Click);
                    out.push(SlotEvent::Sort)
                }
                (b, Some(c)) if c.data.is_none() => {
                    let n = if b == Button::Right { 1 } else { c.count };
                    ctx.cursor().0 = (c.count > n).then(|| c.with_count(c.count - n));
                    let at = Target {
                        region: Region::Player,
                        index: 0,
                    };
                    record_n(&mut self.ops, at, KIND_THROW, 0, 0, n);
                    self.sounds.push(UiSound::Click);
                    out.push(SlotEvent::Dropped(c.with_count(n)));
                }
                _ => {}
            }
            return;
        };
        if button == Button::Middle {
            if self.clone_on_middle {
                if t.region != Region::Result && ctx.cursor().0.is_none() {
                    let held = ctx.parts(t.region).and_then(|(inv, _)| inv.get(t.index));
                    if let Some(s) = held {
                        if clone_full(&mut self.ops, reg, ctx.cursor(), s) {
                            self.sounds.push(UiSound::Click);
                            out.push(SlotEvent::Changed);
                        }
                    }
                }
            } else if t.region == Region::Player {
                record(&mut self.ops, t, KIND_LOCK, 0, 0);
                out.push(SlotEvent::ToggleLock(t.index));
            }
            return;
        }
        if t.region == Region::Result {
            ctx.take_result(reg, shift);
            record(&mut self.ops, t, KIND_CRAFT, 0, u8::from(shift));
        } else if shift && button == Button::Left {
            let count = held_count(ctx, t);
            ctx.quick_move(reg, t);
            record_n(&mut self.ops, t, KIND_QUICK, 0, 0, count);
        } else if ctx.cursor().0.is_some() {
            // 手里有物品时先不动，松开时再判断是点击还是拖动分配。
            self.drag = Some(Drag {
                button,
                cells: vec![t],
            });
            return;
        } else {
            click(reg, ctx, t, button, &mut self.ops);
        }
        ctx.changed();
        self.sounds.push(UiSound::Click);
        out.push(SlotEvent::Changed);
    }
}

/// 照着 `like` 往空光标上放一整组，服务端走创造取物的“取满”。带附加数据的物品取不出原样，不复制。
pub(crate) fn clone_full(
    ops: &mut Vec<SlotOp>,
    reg: &ItemRegistry,
    cursor: &mut Cursor,
    like: ItemStack,
) -> bool {
    if like.data.is_some() {
        return false;
    }
    record_palette(ops, like.item.0, PALETTE_FILL);
    cursor.0 = Some(like.with_count(reg.max_stack(like.item)));
    true
}
