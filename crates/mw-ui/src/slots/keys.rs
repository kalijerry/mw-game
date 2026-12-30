//! 指着一格按键：数字键与快捷栏互换、副手键与副手互换、丢弃键丢出。
//!
//! 全部拆成普通的左键点选和“从光标丢出”，服务端走的就是这两条现成的命令，
//! 所以本机和服务端结果一致，不另开一种操作。联机机器格的进出按一帧前后
//! 鼠标上的件数认，那种格子要一帧走一步（[`KeyMode::Paced`]）。

use super::*;
use mw_items::ItemStack;
use std::collections::VecDeque;

/// 一格能不能响应这些键，能的话怎么走。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyMode {
    /// 不响应。
    Off,
    /// 当场做完。
    Now,
    /// 分帧做，每帧一步。
    Paced,
}

#[derive(Clone, Copy, Debug)]
enum Step {
    Click(Target),
    /// 手上还有东西、且这一格放得进才点。
    PutBack(Target),
    Throw,
}

/// 排着队的分帧步骤。
#[derive(Clone, Debug, Default)]
pub(super) struct Paced {
    steps: VecDeque<Step>,
    /// 按键那一帧的 `Tick` 不算，避免两步挤进同一帧。
    armed: bool,
}

impl Paced {
    fn start(&mut self, steps: impl IntoIterator<Item = Step>) {
        self.steps = steps.into_iter().collect();
        self.armed = false;
    }
}

fn content(ctx: &mut dyn Containers, t: Target) -> Option<ItemStack> {
    let (inv, _) = ctx.parts(t.region)?;
    (t.index < inv.len()).then(|| inv.get(t.index))?
}

impl SlotPanel {
    /// 指针下能响应这些键的格子：手上空着、不是成品格、窗口允许这一区。
    fn key_target(&self, ctx: &mut dyn Containers) -> Option<Target> {
        let t = self.hit()?;
        let free = ctx.cursor().0.is_none() && self.paced.steps.is_empty();
        let on = ctx.hand_keys(t.region) != KeyMode::Off;
        (free && t.region != Region::Result && on).then_some(t)
    }

    fn left(&mut self, reg: &ItemRegistry, ctx: &mut dyn Containers, t: Target) {
        click(reg, ctx, t, Button::Left, &mut self.ops);
        ctx.changed();
    }

    /// 把指着的格子和 `other` 整堆对调。同种物品不动，避免两堆并成一堆。
    pub(super) fn swap_with(
        &mut self,
        reg: &ItemRegistry,
        ctx: &mut dyn Containers,
        other: Target,
    ) -> bool {
        let Some(t) = self.key_target(ctx).filter(|&t| t != other) else {
            return false;
        };
        if ctx.parts(other.region).is_none() {
            return false;
        }
        let (here, there) = (content(ctx, t), content(ctx, other));
        match (here, there) {
            (None, None) => return false,
            (Some(a), Some(b)) if a.same_kind(&b) => return false,
            _ => {}
        }
        // 放不进指着的格子（机器的出料格之类）就整个不做。
        if there.is_some_and(|s| !ctx.allows(t, s.item)) {
            return false;
        }
        let (first, second) = if here.is_some() {
            (t, other)
        } else {
            (other, t)
        };
        if ctx.hand_keys(t.region) == KeyMode::Paced {
            let third = (here.is_some() && there.is_some()).then_some(Step::PutBack(first));
            let steps = [Step::Click(first), Step::Click(second)];
            self.paced.start(steps.into_iter().chain(third));
            self.step_now(reg, ctx);
        } else {
            self.left(reg, ctx, first);
            self.left(reg, ctx, second);
            if ctx.cursor().0.is_some() {
                self.left(reg, ctx, first);
            }
        }
        self.sounds.push(UiSound::Click);
        true
    }

    /// 丢出指着的那格：一件，`all` 时整堆。带附加数据的物品地上存不住，不丢。
    pub(super) fn drop_from(
        &mut self,
        reg: &ItemRegistry,
        ctx: &mut dyn Containers,
        all: bool,
    ) -> Option<ItemStack> {
        let t = self.key_target(ctx)?;
        let stack = content(ctx, t).filter(|s| s.data.is_none())?;
        if ctx.hand_keys(t.region) == KeyMode::Paced {
            // 要几件就从机器拿几件到手上，下一步再丢：出料格放不回去。
            let n = if all { stack.count } else { 1 };
            let (inv, cur) = ctx.parts(t.region)?;
            inv.set(
                t.index,
                (stack.count > n).then(|| stack.with_count(stack.count - n)),
            );
            cur.0 = Some(stack.with_count(n));
            ctx.changed();
            self.paced.start([Step::Throw]);
            return None;
        }
        self.left(reg, ctx, t);
        let held = ctx.cursor().0?;
        let n = if all { held.count } else { 1 };
        ctx.cursor().0 = (held.count > n).then(|| held.with_count(held.count - n));
        self.record_throw(n);
        // 出料格放不回去，剩下的进背包。
        if let Some(rest) = ctx.cursor().0 {
            let back = if ctx.allows(t, rest.item) {
                Some(t)
            } else {
                room_in_bag(reg, ctx, rest)
            };
            if let Some(back) = back {
                self.left(reg, ctx, back);
            }
        }
        self.sounds.push(UiSound::Click);
        Some(held.with_count(n))
    }

    fn record_throw(&mut self, n: u32) {
        let at = Target {
            region: Region::Player,
            index: 0,
        };
        record_n(&mut self.ops, at, KIND_THROW, 0, 0, n);
    }

    /// 走排着的第一步。
    fn step_now(&mut self, reg: &ItemRegistry, ctx: &mut dyn Containers) -> Option<ItemStack> {
        match self.paced.steps.pop_front()? {
            Step::Click(t) => self.left(reg, ctx, t),
            Step::PutBack(t) => {
                let held = ctx.cursor().0?;
                if content(ctx, t).is_none_or(|s| s.same_kind(&held)) {
                    self.left(reg, ctx, t);
                }
            }
            Step::Throw => {
                let held = ctx.cursor().0.take()?;
                self.record_throw(held.count);
                ctx.changed();
                return Some(held);
            }
        }
        None
    }

    /// 每帧一次：走分帧操作的下一步，返回这一步丢出的东西。
    pub(crate) fn step(
        &mut self,
        reg: &ItemRegistry,
        ctx: &mut dyn Containers,
    ) -> Option<ItemStack> {
        if !std::mem::replace(&mut self.paced.armed, true) {
            return None;
        }
        self.step_now(reg, ctx)
    }
}

/// 背包里能整叠收下 `stack` 的格子：先找同种的。
fn room_in_bag(reg: &ItemRegistry, ctx: &mut dyn Containers, stack: ItemStack) -> Option<Target> {
    let (inv, _) = ctx.parts(Region::Player)?;
    let max = reg.max_stack(stack.item);
    let fits = |i: &usize| {
        inv.get(*i)
            .is_some_and(|s| s.same_kind(&stack) && s.count + stack.count <= max)
    };
    let index = (0..inv.len())
        .find(fits)
        .or_else(|| (0..inv.len()).find(|&i| inv.get(i).is_none()))?;
    Some(Target {
        region: Region::Player,
        index,
    })
}
