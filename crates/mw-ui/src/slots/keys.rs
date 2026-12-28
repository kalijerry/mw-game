//! 指着一格按键：数字键与快捷栏互换、副手键与副手互换、丢弃键丢出。
//!
//! 全部拆成普通的左键点选和“从光标丢出”，服务端走的就是这两条现成的命令，
//! 所以本机和服务端结果一致，不另开一种操作。

use super::*;
use mw_items::ItemStack;

fn content(ctx: &mut dyn Containers, t: Target) -> Option<ItemStack> {
    let (inv, _) = ctx.parts(t.region)?;
    (t.index < inv.len()).then(|| inv.get(t.index))?
}

impl SlotPanel {
    /// 指针下能响应这些键的格子：手上空着、不是成品格、窗口允许这一区。
    fn key_target(&self, ctx: &mut dyn Containers) -> Option<Target> {
        let t = self.hit()?;
        let free = ctx.cursor().0.is_none();
        (free && t.region != Region::Result && ctx.hand_keys(t.region)).then_some(t)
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
        self.left(reg, ctx, first);
        self.left(reg, ctx, second);
        if ctx.cursor().0.is_some() {
            self.left(reg, ctx, first);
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
        content(ctx, t).filter(|s| s.data.is_none())?;
        self.left(reg, ctx, t);
        let held = ctx.cursor().0?;
        let n = if all { held.count } else { 1 };
        ctx.cursor().0 = (held.count > n).then(|| held.with_count(held.count - n));
        let at = Target {
            region: Region::Player,
            index: 0,
        };
        record_n(&mut self.ops, at, KIND_THROW, 0, 0, n);
        if ctx.cursor().0.is_some() {
            self.left(reg, ctx, t);
        }
        self.sounds.push(UiSound::Click);
        Some(held.with_count(n))
    }
}
