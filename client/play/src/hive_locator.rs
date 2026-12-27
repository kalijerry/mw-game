//! 蜂巢定位器：在已载入的区块里找每种野蜂巢最近的一处，报相对方位和距离。
//! 联机也在本机读，看的是已经收到的区块。

use crate::survival::Survival;
use mw_player::{cell_at, UseAction};
use mw_world::{BlockAccess, BlockPos, BlockRegistry, Coord, Registry};

/// 定位器物品键名。
const LOCATOR: &str = "tool_hive_locator";
/// 五种野蜂巢，同时是语言条目后缀。
const KINDS: [&str; 5] = ["field", "shade", "frost", "marsh", "deep"];
/// 水平与竖直的搜索半径（格）。
const RADIUS: Coord = 96;
const HEIGHT: Coord = 40;

/// 以 `origin` 为中心扫一遍，返回每个目标最近一处的相对坐标。
fn nearest_each<T: PartialEq + Copy>(
    origin: [Coord; 3],
    targets: &[T],
    radius: Coord,
    height: Coord,
    block: impl Fn([Coord; 3]) -> Option<T>,
) -> Vec<Option<[Coord; 3]>> {
    let mut best: Vec<Option<(Coord, [Coord; 3])>> = vec![None; targets.len()];
    for dx in -radius..=radius {
        for dz in -radius..=radius {
            for dy in -height..=height {
                let at = [origin[0] + dx, origin[1] + dy, origin[2] + dz];
                let Some(found) = block(at) else {
                    continue;
                };
                let Some(i) = targets.iter().position(|&t| t == found) else {
                    continue;
                };
                let d = dx * dx + dy * dy + dz * dz;
                if best[i].is_none_or(|(old, _)| d < old) {
                    best[i] = Some((d, [dx, dy, dz]));
                }
            }
        }
    }
    best.into_iter().map(|b| b.map(|(_, o)| o)).collect()
}

fn line(kind: &str, o: [Coord; 3]) -> String {
    let name = crate::i18n::tr(&format!("play.husbandry.locator.{kind}"));
    let [dx, dy, dz] = o.map(|v| format!("{v:+}"));
    let dist = (o.iter().map(|&v| (v * v) as f64).sum::<f64>()).sqrt();
    crate::i18n::tr_args(
        "play.husbandry.locator.found",
        &[
            ("kind", &name),
            ("dx", &dx),
            ("dy", &dy),
            ("dz", &dz),
            ("dist", &dist.round().to_string()),
        ],
    )
}

impl crate::game::VoxelGame {
    /// 手持定位器对空右键：把读数写进提示。返回这次右键是否已经用掉。
    pub(crate) fn use_hive_locator(
        &mut self,
        use_pressed: bool,
        action: Option<UseAction>,
        survival: Option<&Survival<'_>>,
        notes: &mut Vec<String>,
    ) -> bool {
        let held = survival.and_then(|s| Some(s.items.get(s.inv.held()?.item)));
        if !use_pressed
            || matches!(action, Some(UseAction::Use(_)))
            || held.is_none_or(|d| d.key != LOCATOR)
        {
            return false;
        }
        notes.extend(readings(
            &self.registry,
            self.dim.streamer.world(),
            self.player.body.pos,
        ));
        true
    }
}

fn readings(registry: &Registry, world: &impl BlockAccess, feet: glam::DVec3) -> Vec<String> {
    let f = cell_at(feet);
    let (kinds, ids): (Vec<_>, Vec<_>) = KINDS
        .iter()
        .filter_map(|k| Some((*k, registry.lookup(&format!("base:wild_hive_{k}"))?)))
        .unzip();
    let found = nearest_each([f.x, f.y, f.z], &ids, RADIUS, HEIGHT, |[x, y, z]| {
        world.block(BlockPos::new(x, y, z))
    });
    let lines: Vec<_> = kinds
        .iter()
        .zip(found)
        .filter_map(|(kind, o)| Some(line(kind, o?)))
        .collect();
    if lines.is_empty() {
        let radius = RADIUS.to_string();
        return vec![crate::i18n::tr_args(
            "play.husbandry.locator.none",
            &[("radius", &radius)],
        )];
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::nearest_each;

    #[test]
    fn keeps_the_closest_hive_of_each_kind() {
        let hives = [([3, 0, 0], 'a'), ([-8, 1, 0], 'a'), ([0, 0, -5], 'b')];
        let found = nearest_each([0, 0, 0], &['a', 'b', 'c'], 10, 4, |at| {
            hives.iter().find(|h| h.0 == at).map(|h| h.1)
        });
        assert_eq!(found, [Some([3, 0, 0]), Some([0, 0, -5]), None]);
    }
}
