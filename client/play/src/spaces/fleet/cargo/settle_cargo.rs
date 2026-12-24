//! 从 `cargo` 拆出：`settle_cargo`、`spill`、`return_strays`。

use super::*;

impl VoxelGame {
    /// 撞碎、撞断以后：内容跟着方块去新的那一辆，方块没了的掉出来。
    pub(in super::super) fn settle_cargo(
        &mut self,
        out: &Outcome,
        mut survival: Option<&mut Survival<'_>>,
    ) {
        let held = |game: &Self| {
            let base = &game.dim.simulation.state().base;
            let mut all = pockets::all(&base.chests, &base.furnaces);
            all.extend(game.works_pockets());
            all
        };
        if out.lost.is_empty() && out.split.is_empty() && out.gone.is_empty() {
            return;
        }
        let changed = out
            .lost
            .iter()
            .map(|l| l.from.0)
            .chain(out.gone.iter().copied());
        let changed: Vec<_> = changed
            .chain(out.split.iter().flat_map(|(old, new)| [*old, *new]))
            .collect();
        for key in changed {
            self.touch_works(key);
        }
        let had = held(self);
        if had.is_empty() {
            return;
        }
        let mut moves = Vec::new();
        for &at in &had {
            let Some((key, cell)) = pocketed(at) else {
                continue;
            };
            let heir = out.split.iter().map(|(_, new)| *new).find(|new| {
                *new != key
                    && elders(&out.split, *new).any(|k| k == key)
                    && self.space_block(*new, cell).is_some_and(|b| b != AIR)
            });
            if let Some(new) = heir {
                moves.push((at, pocket(new, cell)));
            }
        }
        // 先跟着走，再倒出碎掉的：倒出时工厂会把没了方块的机器拆掉。
        if !moves.is_empty() {
            self.rehome(&moves);
            self.haul_works(&moves, 0);
        }
        for lost in &out.lost {
            let (key, cell) = lost.from;
            let at = elders(&out.split, key).map(|k| pocket(k, cell));
            for at in at.filter(|p| had.contains(p)).collect::<Vec<_>>() {
                self.spill(at, lost.at, survival.as_deref_mut());
            }
        }
        self.sync_works();
        self.drop_stowed();
        self.drop_spilled();
    }

    /// 倒出一个口袋。背包装不下的附加数据物品留在口袋里，以后再给。
    pub(in super::super) fn spill(
        &mut self,
        at: BlockPos,
        to: [f64; 3],
        survival: Option<&mut Survival<'_>>,
    ) {
        let stacks = self.take_pocket(at);
        let left = self.hand_out(stacks, (None, to), false, survival);
        if left.is_empty() {
            return;
        }
        if let Some(state) = self.dim.simulation.edit(CHESTS_ID) {
            pockets::keep(&mut state.base.chests, at, left);
            self.dim.spaces.strays = true;
        }
    }
}
