//! 畜栏自动化：饲料机从紧挨它的箱子取料喂进饲槽，收集器把畜栏产出放进紧挨它的箱子。
//! 箱子改动走容器域日志，写成功后才改畜栏。

use crate::authority::state::AuthorityState;
use crate::authority::writers;
use anyhow::Result;
use mw_coord::Coord;
use mw_mod_containers::{supply_put, supply_take, ContainersStage};
use mw_mod_husbandry::host::{
    COLLECTOR_BLOCK, FEEDER_BLOCK, FEED_MIX_ITEM, FEED_MIX_UNITS, FODDER_ITEM,
};
use mw_session::{Digest, OpId, PlayerId};
use std::collections::BTreeMap;

fn around([x, y, z]: [Coord; 3]) -> [[Coord; 3]; 6] {
    [
        [x - 1, y, z],
        [x + 1, y, z],
        [x, y, z - 1],
        [x, y, z + 1],
        [x, y - 1, z],
        [x, y + 1, z],
    ]
}

impl AuthorityState {
    /// 给挨着饲料机的饿槽续一份料，把挨着收集器的畜栏产出运进箱子。
    pub(super) fn tend_pens(&mut self) -> Result<()> {
        let Some(pens) = self.dim.husbandry.as_ref() else {
            return Ok(());
        };
        let troughs: Vec<_> = pens.host.pasture().pens().keys().copied().collect();
        for trough in troughs {
            let (feed_boxes, out_boxes) = {
                let name = self.block_names_near()?;
                let boxes = |device: &str| -> Vec<[Coord; 3]> {
                    around(trough)
                        .into_iter()
                        .filter(|&at| name(at) == Some(device))
                        .flat_map(around)
                        .collect()
                };
                (boxes(FEEDER_BLOCK), boxes(COLLECTOR_BLOCK))
            };
            // 自动件没有归属，上锁的箱子不碰。
            let open = |mut boxes: Vec<[Coord; 3]>| {
                boxes.retain(|&at| self.chests.containers.locks.allows(at, 0));
                boxes
            };
            let (feed_boxes, out_boxes) = (open(feed_boxes), open(out_boxes));
            if !feed_boxes.is_empty() {
                self.feed_from(trough, &feed_boxes)?;
            }
            if !out_boxes.is_empty() {
                self.ship_to(trough, &out_boxes)?;
            }
        }
        Ok(())
    }

    fn feed_from(&mut self, trough: [Coord; 3], boxes: &[[Coord; 3]]) -> Result<()> {
        if !self
            .dim
            .husbandry
            .as_ref()
            .is_some_and(|p| p.host.hungry(trough))
        {
            return Ok(());
        }
        for item in [FEED_MIX_ITEM, FODDER_ITEM] {
            let want = BTreeMap::from([(item.to_owned(), 1)]);
            let Some(stage) = supply_take(&self.chests.containers, boxes, &want) else {
                continue;
            };
            if !self.commit_pen_boxes(stage)? {
                break;
            }
            let units = if item == FEED_MIX_ITEM {
                FEED_MIX_UNITS
            } else {
                1
            };
            if let Some(pens) = self.dim.husbandry.as_mut() {
                pens.host.stock_feed(trough, units);
            }
            break;
        }
        Ok(())
    }

    fn ship_to(&mut self, trough: [Coord; 3], boxes: &[[Coord; 3]]) -> Result<()> {
        let Some(pens) = self.dim.husbandry.as_ref() else {
            return Ok(());
        };
        for (item, count) in pens.host.produced(trough) {
            let Some(stage) = supply_put(&self.chests.containers, boxes, &item, count) else {
                continue;
            };
            if self.commit_pen_boxes(stage)? {
                if let Some(pens) = self.dim.husbandry.as_mut() {
                    pens.host.shipped(trough, &item);
                }
            }
        }
        Ok(())
    }

    fn commit_pen_boxes(&mut self, stage: ContainersStage) -> Result<bool> {
        let Some(part) = self.chest_part(&stage) else {
            return Ok(false);
        };
        let at = self.world.now_ms();
        let op = self.chests.rev() + 1;
        let who = (PlayerId(writers::HOPPER), OpId(op), at, Digest(0));
        let ledger = crate::authority::handoff::Ledger::Server;
        self.log_parts(ledger, who, mw_journal::Handoff::None, vec![part], &[])?;
        self.chests.commit(stage, at);
        Ok(true)
    }
}
