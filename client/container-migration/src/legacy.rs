//! 只用于 v1/v2 数字槽。冻结旧登记结果，增删当前物品不会改变旧编号的含义。
//! `catalog.txt` 前 356 项来自旧版默认表加门、床，按分段插入后的次序分组；末尾是三个可选包。
use crate::codec::Reader;
use mw_items::{ItemId, ItemRegistry};
use mw_runtime::profile::{WorldProfile, RECORD_KEY};
use mw_save::WorldMeta;
use mw_world::put_pos;

const TABLE: &str = include_str!("legacy/catalog.txt");
/// 所有历史玩法包组合共享的稳定前缀长度。
pub const PREFIX: usize = 12;
/// 箱子域 v1 载荷中每只箱子的固定槽数。
pub const CHESTS_V1_SLOTS: usize = 27;
const PACKS: [&str; 5] = ["factory", "vault", "farm", "husbandry", "combat"];

/// 按玩法包位掩码与是否包含门、床展开冻结的历史物品键列表。
pub fn table(mask: usize, door: bool) -> Vec<&'static str> {
    TABLE
        .lines()
        .flat_map(|line| {
            let mut fields = line.split_ascii_whitespace();
            let pack = fields.next().unwrap();
            let enabled = pack == "base"
                || PACKS
                    .iter()
                    .position(|&s| s == pack)
                    .is_some_and(|i| mask & (1 << i) != 0);
            fields.filter(move |key| enabled && (door || !matches!(*key, "wooden_door" | "bed")))
        })
        .collect()
}

/// 将箱子域 v1 载荷转换为 v2：仅补齐每只箱子的固定格数字段，保留原编号与数量字节。
pub fn chests_v1_to_v2(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let mut r = Reader(bytes);
    if r.take(1)? != [1] {
        return Err("旧箱版本不匹配".into());
    }
    let n = r.word()?;
    let mut out = vec![2];
    out.extend(n.to_le_bytes());
    for _ in 0..n {
        put_pos(&mut out, r.pos()?);
        out.extend((CHESTS_V1_SLOTS as u32).to_le_bytes());
        out.extend(r.take(CHESTS_V1_SLOTS * 8)?);
    }
    r.finish()?;
    Ok(out)
}

/// 依据存盘原始元数据把 v1/v2 数字物品编号映射回当前注册表的 `ItemId`。
pub struct Legacy<'a> {
    meta: &'a WorldMeta,
    candidates: Vec<Vec<&'static str>>,
}

impl<'a> Legacy<'a> {
    /// 以存档原始世界元数据创建解析器；候选表在遇到前缀以外的编号时才懒初始化。
    pub fn new(meta: &'a WorldMeta) -> Self {
        Self {
            meta,
            candidates: Vec::new(),
        }
    }

    fn prepare(&mut self) -> Result<(), String> {
        let record = self
            .meta
            .records
            .get(RECORD_KEY)
            .ok_or("缺少 profile，请核对原玩法包组合并恢复配置后重试")?;
        let profile = WorldProfile::decode(record)?;
        let mut mask = 0;
        for name in &profile.packs {
            let key = name.strip_prefix("base:pack_").unwrap_or(name);
            let i = PACKS
                .iter()
                .position(|&p| p == key)
                .ok_or_else(|| format!("未知原玩法包 {name}，请恢复原物品表"))?;
            mask |= 1 << i;
        }
        if mask & 3 == 2 {
            return Err("旧配置的库网缺少工厂包".into());
        }
        // 读取原始名称表，不用当前构建补过名称的 DirStore::meta()。
        let has = |s: &str| self.meta.names.names().iter().any(|n| n == s);
        let explicit = record
            .split_ascii_whitespace()
            .any(|s| s.starts_with("packs="));
        let ambiguous = !explicit
            || (mask == 0
                && (!has("base:chest")
                    || has("base:chest_iron")
                    || has("base:warehouse")
                    || has("base:farmland")
                    || has("base:trough")));
        let doors = has(mw_sandbox::doors::WOODEN_DOOR_LOWER_CLOSED);
        for m in 0..32 {
            if m & 3 == 2 || (!ambiguous && m != mask) {
                continue;
            }
            if doors || !has("base:chest") {
                self.candidates.push(table(m, true));
            }
            if !doors {
                self.candidates.push(table(m, false));
            }
        }
        Ok(())
    }

    /// 将旧版数字编号解析为当前物品表里的 `ItemId`。候选表不唯一或缺失目标物品时报错。
    pub fn resolve(&mut self, id: u32, items: &ItemRegistry) -> Result<ItemId, String> {
        let idx = id as usize;
        let key = if idx < PREFIX {
            TABLE
                .lines()
                .flat_map(|l| l.split_whitespace().skip(1))
                .nth(idx)
                .unwrap()
        } else {
            if self.candidates.is_empty() {
                self.prepare()?;
            }
            let mut keys = self.candidates.iter().map(|t| t.get(idx).copied());
            let first = keys.next().flatten();
            if let Some(second) = keys.find(|&k| k != first) {
                return Err(format!(
                    "原表不唯一（{first:?} / {second:?}），请核对原玩法包组合与表版本后重试"
                ));
            }
            first.ok_or("编号超出原物品表")?
        };
        items.id(key).ok_or_else(|| format!("当前表缺少物品 {key}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_historical_tables_have_the_same_prefix() {
        for mask in 0..32 {
            if mask & 3 != 2 {
                assert_eq!(&table(mask, false)[..PREFIX], &table(0, true)[..PREFIX]);
            }
        }
        assert_eq!(table(0, true)[12], "glass");
        assert_eq!(table(3, true)[12], "wire");
        assert_eq!(table(3, true)[175], "wooden_door");
        assert_eq!(table(3, false)[175], "cable_t0");
    }
}
