//! 装进接口和无线接入点的功能卡：种类、张数上限、效果和存档。

use super::Ports;
use crate::VaultNet;
use mw_save::{Reader, Writer};
use mw_vault::wireless::BASE_RADIUS;
use mw_world::{BlockAccess, BlockId, BlockPos};

/// 一个接口最多装的加速卡张数。
pub const PORT_CARD_SLOTS: u8 = 4;
/// 加速卡的物品登记键。
pub const SPEED_CARD: &str = "vault_card_speed";
/// 每张增程件给无线接入点加的覆盖半径，格（暂定值）。
pub const RANGE_STEP: i64 = 8;
/// 装满增程件的接入点的覆盖半径。
pub const MAX_POINT_RADIUS: i64 = BASE_RADIUS + RANGE_STEP * 4;

/// 能装进方块的功能卡。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpgradeCard {
    /// 加速卡：导入口、导出口每张速度翻倍。
    Speed,
    /// 容量卡：导入口、导出口每张多一个指定格。
    Capacity,
    /// 反相卡：导入口的名单改成“列出的不收”。
    Invert,
    /// 增程件：无线接入点每张扩大覆盖。
    Range,
    /// 模糊卡：导出口把磨损或附加数据不同的同种物品也算上。
    Fuzzy,
    /// 制作卡：导出口缺货时自动下单。
    Craft,
    /// 信号卡：接口挨着点亮的信号件才工作。
    Signal,
}

/// 一处方块里各种卡的张数，按 [`UpgradeCard::ALL`] 的顺序。
pub(crate) type Cards = [u8; UpgradeCard::ALL.len()];

impl UpgradeCard {
    /// 全部种类。
    pub const ALL: [Self; 7] = [
        Self::Speed,
        Self::Capacity,
        Self::Invert,
        Self::Range,
        Self::Fuzzy,
        Self::Craft,
        Self::Signal,
    ];

    /// 这种卡的物品登记键。
    pub fn item(self) -> &'static str {
        match self {
            Self::Speed => SPEED_CARD,
            Self::Capacity => "vault_card_cap",
            Self::Invert => "vault_card_invert",
            Self::Range => "vault_card_range",
            Self::Fuzzy => "vault_card_fuzzy",
            Self::Craft => "vault_card_craft",
            Self::Signal => "vault_card_signal",
        }
    }

    /// 物品是哪种功能卡。
    pub fn of(item: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.item() == item)
    }

    /// 一处最多装几张。
    pub fn max(self) -> u8 {
        match self {
            Self::Invert | Self::Fuzzy | Self::Craft | Self::Signal => 1,
            _ => PORT_CARD_SLOTS,
        }
    }
}

/// 装着 `cards` 张加速卡的口一拍最多搬的件数：每张翻一倍，4、8、16、32、64。
/// 液体的每拍毫升数同样翻倍。
pub fn port_batch(cards: u8) -> u32 {
    super::PORT_BATCH << cards.min(PORT_CARD_SLOTS)
}

impl Ports {
    pub(super) fn save_cards(&self, w: &mut Writer) {
        w.u32(self.cards.len() as u32);
        for (pos, cards) in &self.cards {
            w.pos(*pos);
            for &n in cards {
                w.u8(n);
            }
        }
    }

    /// 版本 4 只有加速卡张数，版本 5 是前四种。
    pub(super) fn load_cards(&mut self, r: &mut Reader<'_>, version: u8) -> Result<(), String> {
        for _ in 0..r.u32()? {
            let pos = r.pos()?;
            let mut cards = Cards::default();
            if version == 4 {
                cards[0] = u8::try_from(r.u32()?).map_err(|_| "库网接口卡数越界")?;
            } else {
                let kinds = if version == 5 { 4 } else { cards.len() };
                for n in &mut cards[..kinds] {
                    *n = r.u8()?;
                }
            }
            if UpgradeCard::ALL
                .iter()
                .any(|&k| cards[k as usize] > k.max())
            {
                return Err("库网接口卡数越界".into());
            }
            self.cards.insert(pos, cards);
        }
        Ok(())
    }
}

impl VaultNet {
    /// `pos` 处装着几张 `kind` 卡。
    pub fn card_count(&self, pos: BlockPos, kind: UpgradeCard) -> u8 {
        self.ports.cards.get(&pos).map_or(0, |c| c[kind as usize])
    }

    /// `pos` 处接口里的加速卡张数。
    pub fn port_cards(&self, pos: BlockPos) -> u8 {
        self.card_count(pos, UpgradeCard::Speed)
    }

    /// `pos` 处的接口能指定几样物品。
    pub fn filter_slots(&self, pos: BlockPos) -> u8 {
        1 + self.card_count(pos, UpgradeCard::Capacity)
    }

    /// `pos` 处无线接入点的覆盖半径，格。
    pub fn point_radius(&self, pos: BlockPos) -> i64 {
        BASE_RADIUS + RANGE_STEP * i64::from(self.card_count(pos, UpgradeCard::Range))
    }

    /// `pos` 处的方块收不收 `kind` 卡。`ports` 是导入口和导出口，`point` 是无线接入点。
    pub(crate) fn takes_card(
        &mut self,
        pos: BlockPos,
        kind: UpgradeCard,
        world: &dyn BlockAccess,
        [import, export]: [Option<BlockId>; 2],
        point: Option<BlockId>,
    ) -> bool {
        let block = world.block(pos);
        if block.is_none() {
            return false;
        }
        match kind {
            UpgradeCard::Range => block == point,
            UpgradeCard::Invert => block == import && self.is_port(pos),
            UpgradeCard::Fuzzy | UpgradeCard::Craft => block == export && self.is_port(pos),
            _ => (block == import || block == export) && self.is_port(pos),
        }
    }

    /// 装一张卡；这种卡装满了返回 `false`。
    pub(crate) fn add_card(&mut self, pos: BlockPos, kind: UpgradeCard) -> bool {
        if self.card_count(pos, kind) >= kind.max() {
            return false;
        }
        self.ports.cards.entry(pos).or_default()[kind as usize] += 1;
        true
    }

    /// `pos` 处装着的全部卡，按物品键逐张列出。
    pub fn cards_at(&self, pos: BlockPos) -> Vec<&'static str> {
        let each =
            |k: UpgradeCard| std::iter::repeat_n(k.item(), usize::from(self.card_count(pos, k)));
        UpgradeCard::ALL.into_iter().flat_map(each).collect()
    }

    /// 取出全部的卡；本来没有返回 `false`。指定格随容量卡一起收回。
    pub(crate) fn clear_cards(&mut self, pos: BlockPos) -> bool {
        let had = self.ports.cards.remove(&pos).is_some();
        if let Some(list) = self.ports.filters.get_mut(&pos) {
            list.truncate(1);
        }
        had
    }
}
