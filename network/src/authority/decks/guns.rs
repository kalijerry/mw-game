//! 无装甲船的中弹结算。物理拆分、箱子和机器的迁移与撞碎共用一条交接日志。

use crate::authority::exec_deck_drops::change_craft;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::bulk::ChunkEdits;
use anyhow::Result;
use mw_fleet::{Lost, Outcome, SpaceKey};
use mw_session::PlayerId;
use mw_world::{BlockPos, Coord, AIR};

impl AuthorityState {
    pub(in crate::authority) fn break_hull(
        &mut self,
        key: SpaceKey,
        cells: Vec<BlockPos>,
        player: PlayerId,
    ) -> Result<()> {
        if cells.is_empty() {
            return Ok(());
        }
        let pre = self.space_drop_poses();
        let mut out = Outcome::default();
        let mut fragments = vec![key];
        for p in cells {
            // 前面的穿孔可能已将后续命中格切到新碎片，局部坐标不变。
            let Some((key, block)) = fragments.iter().find_map(|&k| {
                let b = self.decks.spaces.get(k)?.get(p);
                (b != AIR).then_some((k, b))
            }) else {
                continue;
            };
            let Some(fleet) = self.decks.yard.as_ref().map(|y| &y.fleet) else {
                break;
            };
            let Some(pose) = fleet.pose(key) else {
                continue;
            };
            let at = pose.point_out([p.x, p.y, p.z].map(|v| v as f64 + 0.5));
            let [x, y, z] = at.map(|v| v.floor() as Coord);
            if !self.grants.may_edit(player, BlockPos::new(x, y, z).chunk()) {
                continue;
            }
            // 已冻结或编辑失败时该格会复原，不能重复发掉落。
            let Ok(more) = change_craft(self, key, p, AIR) else {
                continue;
            };
            fragments.extend(more.split.iter().map(|&(_, new)| new));
            out.lost.push(Lost {
                block,
                at,
                from: (key, p),
            });
            out.lost.extend(more.lost);
            out.gone.extend(more.gone);
            out.split.extend(more.split);
        }
        if out.lost.is_empty() {
            return Ok(());
        }
        let drops = self.gone_space_drops_payload(&out.gone, &pre);
        self.settle_with_drops(None, &ChunkEdits::new(), &out, drops)
    }
}
