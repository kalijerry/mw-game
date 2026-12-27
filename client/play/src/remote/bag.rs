//! 联机端按背包升级挑要拾取的掉落物：筛掉名单不收的，磁吸的放大半径。
//! 结论仍以服务端为准，这里只少发一些注定被拒的请求。

use crate::{Survival, VoxelGame};
use mw_items::pack_upgrades::{Upgrade, UpgradeKind};
use mw_items::{ItemId, ItemRegistry, PlayerInv};
use mw_world::BlockPos;

/// 一键存入的箱包互转种类，见 `mw_actions`。
const DEPOSIT: u8 = 6;

#[derive(Default)]
struct Rule {
    except: bool,
    ids: Vec<u32>,
}

impl Rule {
    fn of(reg: &ItemRegistry, u: Upgrade) -> Self {
        let ids = u
            .filter
            .iter()
            .filter_map(|k| reg.id(k).map(|i: ItemId| i.0));
        Self {
            except: u.except,
            ids: ids.collect(),
        }
    }

    fn allows(&self, item: u32) -> bool {
        self.ids.is_empty() || self.ids.contains(&item) != self.except
    }
}

/// 身上背包的拾取规则；默认值是没有任何升级。
#[derive(Default)]
pub(crate) struct Pickup {
    filter: Option<Rule>,
    magnet: Option<Rule>,
}

impl Pickup {
    pub(super) fn of(reg: &ItemRegistry, inv: &PlayerInv) -> Self {
        let rule = |kind| inv.upgrade(reg, kind).map(|u| Rule::of(reg, u));
        Self {
            filter: rule(UpgradeKind::Pickup),
            magnet: rule(UpgradeKind::Magnet),
        }
    }

    /// 这种掉落物要不要捡：不收返回 `None`，否则是背包给的磁吸半径（米，没有为 0）。
    pub(super) fn pull(&self, item: u32) -> Option<f32> {
        if self.filter.as_ref().is_some_and(|r| !r.allows(item)) {
            return None;
        }
        let magnet = self.magnet.as_ref().filter(|r| r.allows(item));
        Some(magnet.map_or(0.0, |_| f32::from(mw_items::pack_upgrades::MAGNET_RADIUS)))
    }
}

impl VoxelGame {
    /// 装着一键存入升级时，空手潜行右键箱子：直接把同种的存进去，不开窗。
    pub(crate) fn pick_remote_deposit(
        &mut self,
        input: &mw_player::FrameInput,
        target: Option<mw_player::Hit>,
        survival: Option<&Survival<'_>>,
    ) -> bool {
        let (Some(hit), Some(s)) = (target, survival) else {
            return false;
        };
        if !(input.use_pressed && input.movement.sneak && s.inv.held().is_none())
            || s.inv.upgrade(s.items, UpgradeKind::Deposit).is_none()
        {
            return false;
        }
        let at = BlockPos::new(hit.cell.x, hit.cell.y, hit.cell.z);
        let chests = &self.dim.simulation.state().base.chests;
        if !chests.is_chest(self.dim.streamer.world(), at) {
            return false;
        }
        self.push_remote_use(super::RemoteCmd::Container {
            pos: [hit.cell.x, hit.cell.y, hit.cell.z],
            kind: DEPOSIT,
            slot: 0,
            count: 0,
        });
        true
    }
}
