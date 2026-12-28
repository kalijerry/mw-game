//! 导入口和导出口里的加速卡：张数、每拍件数和存档。

use super::Ports;
use crate::VaultNet;
use mw_save::{Reader, Writer};
use mw_world::{BlockAccess, BlockPos};

/// 一个接口最多装的加速卡张数。
pub const PORT_CARD_SLOTS: u8 = 4;
/// 加速卡的物品登记键。
pub const SPEED_CARD: &str = "vault_card_speed";

/// 装着 `cards` 张加速卡的口一拍最多搬的件数：每张翻一倍，4、8、16、32、64。
/// 液体的每拍毫升数同样翻倍。
pub fn port_batch(cards: u8) -> u32 {
    super::PORT_BATCH << cards.min(PORT_CARD_SLOTS)
}

impl Ports {
    pub(super) fn save_cards(&self, w: &mut Writer) {
        w.u32(self.cards.len() as u32);
        for (pos, &n) in &self.cards {
            w.pos(*pos).u32(u32::from(n));
        }
    }

    pub(super) fn load_cards(&mut self, r: &mut Reader<'_>) -> Result<(), String> {
        for _ in 0..r.u32()? {
            let pos = r.pos()?;
            let n = u8::try_from(r.u32()?).map_err(|_| "库网接口卡数越界")?;
            if n > PORT_CARD_SLOTS {
                return Err("库网接口卡数越界".into());
            }
            self.cards.insert(pos, n);
        }
        Ok(())
    }
}

impl VaultNet {
    /// `pos` 处接口里的加速卡张数。
    pub fn port_cards(&self, pos: BlockPos) -> u8 {
        self.ports.cards.get(&pos).copied().unwrap_or(0)
    }

    /// `pos` 是网络里的导入口或导出口。信号口等别的外接件不收卡。
    pub(crate) fn is_card_port(
        &mut self,
        pos: BlockPos,
        world: &dyn BlockAccess,
        ports: [Option<mw_world::BlockId>; 2],
    ) -> bool {
        self.is_port(pos) && world.block(pos).is_some_and(|b| ports.contains(&Some(b)))
    }

    /// 往接口里装一张卡；装满了返回 `false`。
    pub(crate) fn add_port_card(&mut self, pos: BlockPos) -> bool {
        let n = self.port_cards(pos);
        if n >= PORT_CARD_SLOTS {
            return false;
        }
        self.ports.cards.insert(pos, n + 1);
        true
    }

    /// 取出接口里全部的卡；本来没有返回 `false`。
    pub(crate) fn clear_port_cards(&mut self, pos: BlockPos) -> bool {
        self.ports.cards.remove(&pos).is_some()
    }
}
