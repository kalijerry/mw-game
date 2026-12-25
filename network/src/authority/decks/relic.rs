//! 死在载具或大环上：遗物箱挪到脚边的甲板上，跟着走，不留在半空。
//!
//! 遗物箱照地面的规则先放在主世界（见 `death`），紧接着在这里搬上去。搬动是单独一条日志，
//! 中间崩溃时箱子还在主世界那一格，东西不丢也不会多。
use super::ring_edit::{editable_in, ensure_placeable};
use crate::authority::death_query::DeathNotice;
use crate::authority::death_site::near;
use crate::authority::exec_blocks::inside;
use crate::authority::exec_deck_drops::change_craft;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::bulk::group;
use crate::authority::Aboard;
use anyhow::{Context, Result};
use mw_coord::Coord;
use mw_fleet::{pocket, Outcome, SpaceKey};
use mw_mod_containers::ContainersStage;
use mw_session::PlayerId;
use mw_world::{can_stand, BlockAccess, BlockId, BlockPos, BlockRegistry, AIR};
use std::collections::BTreeSet;

fn cell([x, y, z]: [Coord; 3]) -> BlockPos {
    BlockPos::new(x, y, z)
}

impl AuthorityState {
    /// 死者 `player` 当时站在 `aboard` 上时，把刚放下的遗物箱搬到那里。搬不上去就留在原处。
    pub(in crate::authority) fn board_relic(
        &mut self,
        player: PlayerId,
        aboard: Option<Aboard>,
        notice: Option<DeathNotice>,
    ) {
        let (Some(aboard), Some(at)) = (aboard, notice.and_then(|n| n.relic)) else {
            return;
        };
        if let Err(e) = self.haul_relic(player, &aboard, at) {
            eprintln!("mw-network: 遗物箱没搬上载具或大环：{e:#}");
        }
    }

    fn haul_relic(&mut self, player: PlayerId, aboard: &Aboard, at: [Coord; 3]) -> Result<()> {
        let key = SpaceKey(aboard.space);
        let world = self.piece_of_world(&BTreeSet::from([cell(at).chunk()]))?;
        let block = world.block(cell(at)).context("遗物箱不见了")?;
        let foot = aboard.feet.map(|v| v.floor() as Coord);
        let spot = self.relic_cell(player, key, foot, block)?;
        let mut out = Outcome::default();
        let spot = match self.decks.ring(key) {
            Some((_, space)) => {
                let spot = space.normalize(spot);
                let blocks = self.deck_blocks()?;
                self.decks.set_on_ring(key, spot, block, &*blocks)?;
                spot
            }
            None => {
                out = change_craft(self, key, spot, block)?;
                spot
            }
        };
        let home = pocket(key, spot);
        let mut boxes = ContainersStage::default();
        boxes.relocate([(at, [home.x, home.y, home.z])]);
        let parts = self.chest_part(&boxes).into_iter().collect();
        self.commit_decks(None, &group(&[(at, AIR)]), parts)?;
        self.dim.chests.commit(boxes, self.dim.world.now_ms());
        self.settle_with_drops(None, &Default::default(), &out, None)
    }

    /// 脚边站得住箱子的空格。窄到脚边没有空格时就放在死者站的那一格。
    fn relic_cell(
        &mut self,
        player: PlayerId,
        key: SpaceKey,
        foot: [Coord; 3],
        block: BlockId,
    ) -> Result<BlockPos> {
        let blocks = self.deck_blocks()?;
        let mut others = self.riders(key.0);
        others.retain(|(who, _)| *who != player);
        let ring = self.decks.ring(key).is_some();
        let space = self.decks.spaces.get(key).context("脚下的结构没了")?;
        let mut all = near(foot).into_iter().chain([foot]).map(cell);
        let fits = |p: &BlockPos| {
            let below = space.get(p.offset([0, -1, 0]));
            space.get(*p) == AIR
                && blocks.is_solid(below)
                && can_stand(space, &*blocks, *p, block)
                && inside(&others, *p) == 0
                && (!ring || editable_in(space, *p) && ensure_placeable(space, *p).is_ok())
        };
        all.find(fits).context("脚边没有放得下的地方")
    }
}
