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
        for lost in &out.lost {
            let (key, cell) = lost.from;
            let at = elders(&out.split, key).map(|k| pocket(k, cell));
            for at in at.filter(|p| had.contains(p)).collect::<Vec<_>>() {
                self.spill(at, survival.as_deref_mut());
            }
        }
        self.sync_works();
        self.drop_stowed();
        self.drop_spilled();
    }
}

impl VoxelGame {
    pub(in super::super) fn spill(&mut self, at: BlockPos, survival: Option<&mut Survival<'_>>) {
        let stacks = self.take_pocket(at);
        self.hand_out(stacks, false, survival);
    }
}
