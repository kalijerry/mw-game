//! 轻量版最后一步：摆一条最小的库网线，写一张工艺卡，下第一张自动合成订单。
//! 做法和玩家一样：卡在制卡终端写、插进装配机，单子在终端下；做没做成只看任务书。

mod factory;
#[cfg(test)]
mod tests;

pub use factory::{FACTORY_ORDER_QUEST, FACTORY_ORDER_SIGNAL};

use crate::bot::{Bot, Stuck};
use mw_net::{Carried, DraftNames, GearOp, VaultOp};
use mw_world::BlockPos;

/// 记下第一张订单做完的任务。
pub const ORDER_QUEST: &str = "light:first_order";

/// 订单任务的直接前置；它们没完成时订单信号不计数。
/// 与 `crates/mw-packs/data/editions/light/quests/main_1.json` 中 `light:first_order.requires` 对齐。
const BEFORE_ORDER: [&str; 4] = [
    "light:card_term",
    "light:maker",
    "light:feed",
    "light:feed_term",
];

/// 下单做的东西和件数：两块木板合四根木棍，料最好备。
pub(super) const PRODUCT: (&str, u64) = ("stick", 4);
/// 订单下出去后最多等的游戏秒数。
pub(super) const ORDER_PATIENCE: u32 = 120;

/// 沿 +X 一排的盘架、两段细线和合成终端；制卡终端和装配机挂在细线上面。
pub(super) fn layout(origin: BlockPos) -> [(&'static str, BlockPos); 6] {
    let at = |x, y| origin.offset([x, y, 0]);
    [
        ("vault_rack", at(0, 0)),
        ("vault_line_light", at(1, 0)),
        ("vault_line_light", at(2, 0)),
        ("vault_term_craft", at(3, 0)),
        ("vault_term_card", at(1, 1)),
        ("vault_assembler", at(2, 1)),
    ]
}

impl Bot {
    /// 备齐、摆好、下单，直到任务书记下订单做完。
    pub fn run_first_order(&mut self) -> Result<(), Stuck> {
        self.expect_done(&BEFORE_ORDER)?;
        let line = self.prepare_and_place_vault_line()?;
        self.submit_order(line)?;
        for _ in 0..ORDER_PATIENCE {
            self.wait(1.0);
            if self.quest_rounds(&[ORDER_QUEST])?[0] > 0 {
                return Ok(());
            }
        }
        Err(format!("订单下了 {ORDER_PATIENCE} 秒任务书还没记完成"))
    }

    /// 备齐盘、木板和空白卡，并在身边摆好 6 格库网线。
    pub(super) fn prepare_and_place_vault_line(
        &mut self,
    ) -> Result<[(&'static str, BlockPos); 6], Stuck> {
        for (item, n) in [("vault_disk_1", 1), ("plank", 2), ("vault_rcard_blank", 1)] {
            self.get(item, n)?;
            self.keep(item, n);
        }
        self.lay_vault_line()
    }

    /// 插盘、投料、写卡、装卡并提交 `stick ×4` 自动合成订单，返回合成终端坐标。
    pub(super) fn submit_order(
        &mut self,
        line: [(&'static str, BlockPos); 6],
    ) -> Result<BlockPos, Stuck> {
        let [rack, _, _, term, card_term, assembler] = line.map(|(_, at)| at);
        // 库网要几拍才认出刚摆下的方块。
        self.wait(2.0);
        let slot = self.vault_slot("vault_disk_1")?;
        let disk = Carried::default();
        let insert = GearOp::RackInsert { slot, bay: 0, disk };
        self.vault_order(rack, VaultOp::Gear(insert))?;
        let put = VaultOp::Put {
            slot: self.vault_slot("plank")?,
            item: "plank".into(),
            qty: 2,
        };
        self.vault_order(term, put)?;
        let mut draft = DraftNames::default();
        draft.inputs[0] = Some(("plank".into(), 1));
        draft.inputs[3] = Some(("plank".into(), 1));
        let write = GearOp::CardWrite {
            draft: Box::new(draft),
            blank: Some(self.vault_slot("vault_rcard_blank")?),
        };
        self.vault_order(card_term, VaultOp::Gear(write))?;
        let insert = GearOp::CardInsert {
            provider: [assembler.x, assembler.y, assembler.z],
            card: 0,
            slot: self.vault_slot("vault_rcard_asm")?,
            stack: Carried::default(),
        };
        self.vault_order(term, VaultOp::Gear(insert))?;
        let start = VaultOp::OrderStart {
            item: PRODUCT.0.into(),
            qty: PRODUCT.1,
        };
        self.vault_order(term, start)?;
        Ok(term)
    }

    /// 持有条件是服务端按拍子看背包记的，一拍只能往后解锁一层，所以等一会儿再下结论。
    fn expect_done(&mut self, ids: &[&str]) -> Result<(), Stuck> {
        let mut left = Vec::new();
        for _ in 0..30 {
            let rounds = self.quest_rounds(ids)?;
            let todo = ids.iter().zip(rounds);
            left = todo.filter(|(_, n)| *n == 0).map(|(id, _)| *id).collect();
            if left.is_empty() {
                return Ok(());
            }
            self.wait(1.0);
        }
        Err(format!("前置任务没完成：{}", left.join("、")))
    }

    fn vault_slot(&self, key: &str) -> Result<u16, Stuck> {
        let slot = self.slot_of(key).ok_or_else(|| format!("手上没有 {key}"))?;
        u16::try_from(slot).map_err(|e| e.to_string())
    }

    /// 在身边找一处能放下整排的地方摆好。
    fn lay_vault_line(&mut self) -> Result<[(&'static str, BlockPos); 6], Stuck> {
        let parts = layout(BlockPos::new(0, 0, 0));
        for (item, _) in parts {
            let n = parts.iter().filter(|p| p.0 == item).count() as u32;
            self.get(item, n)?;
            self.keep(item, n);
        }
        let me = self.cell();
        let mut near: Vec<(i32, i32)> = (-6..=6)
            .flat_map(|x| (-6..=6).map(move |z| (x, z)))
            .filter(|&(x, z)| z != 0 || !(-4..=1).contains(&x))
            .collect();
        near.sort_by_key(|&(x, z)| x * x + z * z);
        let spots: Vec<BlockPos> = near.iter().map(|&(x, z)| me.offset([x, 0, z])).collect();
        let flat = find_flat_vault_origin(&spots, |p| self.is_solid(p), |p| self.wet(p));
        // 没有现成的平地就挖出一块：底层地面实、只是上面堆着东西且不浸水的地方。
        let origin = flat
            .or_else(|| {
                let dug = spots.iter().copied();
                dug.filter(|&at| at != me).find(|&at| {
                    has_bottom_floor(at, |p| self.is_solid(p))
                        && layout(at).into_iter().all(|(_, p)| !self.wet(p))
                        && self.level(&base_cells(at)).is_ok()
                })
            })
            .ok_or("身边没有放得下一排库网的平地")?;
        let parts = layout(origin);
        for (item, at) in parts {
            self.place_rig_module(item, at)?;
        }
        Ok(parts)
    }
}

/// 库网线底层 4 格（`y == origin.y`）。
pub(super) fn base_cells(origin: BlockPos) -> Vec<BlockPos> {
    layout(origin)
        .into_iter()
        .map(|(_, p)| p)
        .filter(|p| p.y == origin.y)
        .collect()
}

/// 仅检查底层 4 格正下方是否为实心支撑面；上层挂在细线顶面，不要求底层实心。
pub(super) fn has_bottom_floor(
    origin: BlockPos,
    mut is_solid: impl FnMut(BlockPos) -> bool,
) -> bool {
    base_cells(origin)
        .into_iter()
        .all(|p| is_solid(p.offset([0, -1, 0])))
}

/// 判断 `origin` 处能否直接摆下两层 6 格库网线（底层有实心支撑，全部 6 格非实心且干燥）。
pub(super) fn is_flat_vault_site(
    origin: BlockPos,
    mut is_solid: impl FnMut(BlockPos) -> bool,
    mut is_wet: impl FnMut(BlockPos) -> bool,
) -> bool {
    has_bottom_floor(origin, &mut is_solid)
        && layout(origin)
            .into_iter()
            .all(|(_, p)| !is_solid(p) && !is_wet(p))
}

/// 在候选原点列表中挑选首个可直接平地摆放的位置。
pub(super) fn find_flat_vault_origin(
    spots: &[BlockPos],
    mut is_solid: impl FnMut(BlockPos) -> bool,
    mut is_wet: impl FnMut(BlockPos) -> bool,
) -> Option<BlockPos> {
    spots
        .iter()
        .copied()
        .find(|&at| is_flat_vault_site(at, &mut is_solid, &mut is_wet))
}
