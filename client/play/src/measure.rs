//! 卷尺：手持右键记两个角，报三边长度、体积和直线距离。角与框选工具共用，
//! 选出来的框可以直接复制成蓝图或交给区域建造器。纯本机，不改世界、不耗料。

use crate::game::VoxelGame;
use crate::i18n::{tr, tr_args};
use crate::survival::Survival;
use mw_player::{FrameInput, Hit};
use mw_world::{BlockPos, Coord};

/// 卷尺的物品键。
const TAPE: &str = "base:measure_tape";

/// 两格之间各轴占几格、总格数和中心间直线距离。
fn measure(a: [Coord; 3], b: [Coord; 3]) -> ([u64; 3], u64, f64) {
    let gap = [0, 1, 2].map(|i| a[i].abs_diff(b[i]));
    let size = gap.map(|d| d.saturating_add(1));
    let volume = size.into_iter().fold(1u64, u64::saturating_mul);
    let line = gap
        .map(|d| (d as f64).powi(2))
        .into_iter()
        .sum::<f64>()
        .sqrt();
    (size, volume, line)
}

impl VoxelGame {
    /// 本帧右键且手持卷尺时记角并报数；返回这次右键是否已用掉。
    pub(crate) fn use_measure_tape(
        &mut self,
        input: &FrameInput,
        target: Option<Hit>,
        survival: Option<&Survival<'_>>,
        notes: &mut Vec<String>,
    ) -> bool {
        let held = survival
            .filter(|_| input.use_pressed)
            .and_then(|s| Some(&s.items.get(s.inv.held()?.item).key));
        if held.is_none_or(|key| key != TAPE) {
            return false;
        }
        let Some(hit) = target else {
            return false;
        };
        let c = hit.cell;
        self.mark_corner(BlockPos::new(c.x, c.y, c.z));
        let Some((a, b)) = self.selected() else {
            notes.push(tr("play.build.corner"));
            return true;
        };
        let ([x, y, z], volume, line) = measure([a.x, a.y, a.z], [b.x, b.y, b.z]);
        notes.push(tr_args(
            "play.measure.result",
            &[
                ("x", &x.to_string()),
                ("y", &y.to_string()),
                ("z", &z.to_string()),
                ("volume", &volume.to_string()),
                ("line", &format!("{line:.1}")),
            ],
        ));
        true
    }
}

#[cfg(test)]
mod tests {
    use super::measure;

    #[test]
    fn counts_cells_on_both_ends_across_wide_coordinates() {
        let far: mw_world::Coord = 90_000_000_000;
        let (size, volume, line) = measure([far, 0, 5], [far + 2, 3, 5]);
        assert_eq!((size, volume), ([3, 4, 1], 12));
        assert!((line - 13f64.sqrt()).abs() < 1e-9);
    }
}
