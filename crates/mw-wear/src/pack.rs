//! 背包档位、升级扩容、防嵌套校验、过滤列表与自动吸收规则。
use crate::{WearError, WearState};
use serde::{Deserialize, Serialize};
/// 背包材质档位。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BagTier {
    /// 布袋（9 格）。
    Cloth,
    /// 皮袋（18 格）。
    Leather,
    /// 加固背包（36 格）。
    Reinforced,
}
/// 返回指定档位背包的槽位总数。
pub fn bag_slots(t: BagTier) -> u32 {
    match t {
        BagTier::Cloth => 9,
        BagTier::Leather => 18,
        BagTier::Reinforced => 36,
    }
}
/// 背包过滤列表允许的最大物品种类数。
pub const FILTER_MAX_KINDS: usize = 9;
/// 判断物品是否允许放入背包；背包与远征行囊禁止嵌套。
pub fn can_nest(inner_is_bag_or_expedition: bool) -> bool {
    !inner_is_bag_or_expedition
}
/// 校验将背包从 `from` 升至 `to` 档是否合法；禁止平级或降级，且当前物品格数不得超过目标容量。
pub fn upgrade(from: BagTier, to: BagTier, contents: u32) -> Result<(), WearError> {
    if bag_slots(from) >= bag_slots(to) {
        return Err(WearError::NotAllowed("只能升级背包"));
    }
    if contents > bag_slots(to) {
        return Err(WearError::Full);
    }
    Ok(())
}
/// 单个物品槽位：空槽为 `None`，否则为 `(物品标识, 数量)`。
pub type Slot = Option<(String, u32)>;
pub(crate) fn valid_slots(slots: &[Slot]) -> bool {
    slots
        .iter()
        .flatten()
        .all(|(id, n)| !id.is_empty() && *n > 0)
}
/// 带有档位、槽位与自动吸收过滤列表的背包状态。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bag {
    /// 当前背包档位。
    pub tier: BagTier,
    /// 背包物品槽位列表，合法状态下长度等于 [`bag_slots`]。
    pub slots: Vec<Slot>,
    /// 允许自动吸收的物品标识列表，去重后不超过 [`FILTER_MAX_KINDS`] 种。
    pub filter: Vec<String>,
}
impl WearState for Bag {
    fn valid(&self) -> bool {
        self.slots.len() == bag_slots(self.tier) as usize
            && valid_slots(&self.slots)
            && self.filter.len() <= FILTER_MAX_KINDS
            && self
                .filter
                .iter()
                .enumerate()
                .all(|(i, k)| !k.is_empty() && !self.filter[..i].contains(k))
    }
}
impl Bag {
    /// 创建指定档位、槽位为空且无过滤规则的新背包。
    pub fn new(tier: BagTier) -> Self {
        Self {
            tier,
            slots: vec![None; bag_slots(tier) as usize],
            filter: vec![],
        }
    }
    /// 校验当前数据并升级背包至更高档位，保留原有槽位并补齐空槽。
    pub fn upgrade(&mut self, to: BagTier) -> Result<(), WearError> {
        if !self.valid() {
            return Err(WearError::NotAllowed("背包数据无效"));
        }
        upgrade(self.tier, to, self.slots.iter().flatten().count() as u32)?;
        self.slots.resize(bag_slots(to) as usize, None);
        self.tier = to;
        Ok(())
    }
    /// 设置自动吸收过滤列表；自动去重，拒绝空标识与超出 [`FILTER_MAX_KINDS`] 种的输入。
    pub fn set_filter(&mut self, kinds: &[String]) -> Result<(), WearError> {
        let mut unique = Vec::new();
        for k in kinds {
            if k.is_empty() {
                return Err(WearError::NotAllowed("物品标识为空"));
            }
            if unique.contains(k) {
                continue;
            }
            if unique.len() == FILTER_MAX_KINDS {
                return Err(WearError::TooMany);
            }
            unique.push(k.clone());
        }
        self.filter = unique;
        Ok(())
    }
    /// 按过滤列表尝试将物品并入现有堆叠或填入空槽，返回 `(已吸收数量, 剩余数量)`。
    ///
    /// 调用前宿主须通过物品注册表先调用 [`can_nest`] 防止容器嵌套。
    pub fn absorb(&mut self, item: &str, qty: u32, stack_max: u32) -> (u32, u32) {
        if stack_max == 0 || !self.filter.iter().any(|s| s == item) {
            return (0, qty);
        }
        let mut left = qty;
        for (id, n) in self.slots.iter_mut().flatten() {
            if id != item {
                continue;
            }
            let add = left.min(stack_max.saturating_sub(*n));
            *n += add;
            left -= add;
        }
        for slot in &mut self.slots {
            if left == 0 {
                break;
            }
            if slot.is_none() {
                let add = left.min(stack_max);
                *slot = Some((item.into(), add));
                left -= add;
            }
        }
        (qty - left, left)
    }
}
