//! 从 `item` 拆出：`from_defs`、`add_alias`、`get` 等。

use super::*;

impl ItemRegistry {
    pub(crate) fn from_defs(defs: Vec<ItemDef>) -> Result<Self, DataError> {
        let mut table = ItemTable::default();
        for def in defs {
            if def.max_stack == 0 || def.max_stack > 999 {
                return Err(DataError(format!(
                    "物品 {} 的堆叠上限须在 1 至 999 之间",
                    def.key
                )));
            }
            if let Some(spec) = def.tool {
                if def.max_stack != 1 {
                    return Err(DataError(format!("工具 {} 的堆叠上限必须为 1", def.key)));
                }
                if spec.speed_pct < 100 {
                    return Err(DataError(format!(
                        "工具 {} 的挖掘速度倍率不能低于 100",
                        def.key
                    )));
                }
            }
            if def.durability.is_some() && def.max_stack != 1 {
                return Err(DataError(format!("会用坏的 {} 堆叠上限必须为 1", def.key)));
            }
            if def.grid_tool && def.durability.is_none() {
                return Err(DataError(format!("合成手具 {} 必须写明耐久", def.key)));
            }
            if let Some(spec) = def.weapon {
                if def.max_stack != 1 {
                    return Err(DataError(format!("武器 {} 的堆叠上限必须为 1", def.key)));
                }
                if spec.attack_cooldown_ms == 0 {
                    return Err(DataError(format!("武器 {} 的攻速冷却必须大于 0", def.key)));
                }
                if spec.reach_mm == 0 {
                    return Err(DataError(format!("武器 {} 的射程必须大于 0", def.key)));
                }
            }
            if let Some(spec) = def.armor {
                if def.max_stack != 1 {
                    return Err(DataError(format!("护甲 {} 的堆叠上限必须为 1", def.key)));
                }
                if spec.max_durability == 0 {
                    return Err(DataError(format!(
                        "护甲 {} 的最大耐久度必须大于 0",
                        def.key
                    )));
                }
                if spec.knockback_resistance_permille > 1_000 {
                    return Err(DataError(format!(
                        "护甲 {} 的击退抗性不能超过 1000‰",
                        def.key
                    )));
                }
            }
            let id = ItemId(table.defs.len() as u32);
            if table.by_key.insert(def.key.clone(), id).is_some() {
                return Err(DataError(format!("物品标识重复：{}", def.key)));
            }
            table.defs.push(def);
        }
        Ok(Self {
            table: Arc::new(table),
            ..Self::default()
        })
    }

    /// 让 `alias` 解析为 `target` 的编号。别名与已有键重复或目标不存在时报错。
    pub(crate) fn add_alias(&mut self, alias: &str, target: &str) -> Result<(), DataError> {
        let id = self
            .id(target)
            .ok_or_else(|| DataError(format!("别名 {alias} 的目标 {target} 不存在")))?;
        if Arc::make_mut(&mut self.table)
            .by_key
            .insert(alias.to_owned(), id)
            .is_some()
        {
            return Err(DataError(format!("别名 {alias} 与已有物品键重复")));
        }
        Ok(())
    }

    /// 按编号取物品定义；编号须来自本表，否则越界 panic。
    pub fn get(&self, id: ItemId) -> &ItemDef {
        &self.table.defs[id.0 as usize]
    }

    /// 按标识查编号，未知标识为 None。
    pub fn id(&self, key: &str) -> Option<ItemId> {
        self.table.by_key.get(key).copied()
    }

    /// 物品种类数。
    pub fn len(&self) -> usize {
        self.table.defs.len()
    }

    /// 表中是否没有任何物品。
    pub fn is_empty(&self) -> bool {
        self.table.defs.is_empty()
    }

    /// 按编号顺序遍历全部物品编号。
    pub fn ids(&self) -> impl Iterator<Item = ItemId> {
        (0..self.table.defs.len() as u32).map(ItemId)
    }

    /// 实际堆叠上限：基础上限乘增容倍数；工具恒为 1。
    pub fn max_stack(&self, id: ItemId) -> u32 {
        let base = self.get(id).max_stack;
        if base == 1 {
            return 1;
        }
        base * self.factor.load(Ordering::Relaxed).max(1)
    }

    /// 当前增容堆叠倍数，至少为 1。
    pub fn stack_factor(&self) -> u32 {
        self.factor.load(Ordering::Relaxed).max(1)
    }

    /// 单人游戏里只有一位玩家，倍数跟随玩家装的增容核。
    pub fn set_stack_factor(&self, factor: u32) {
        self.factor.store(factor.max(1), Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fresh_shares_definitions_and_isolates_factor_and_data() {
        let mut orig = ItemRegistry::from_json(
            r#"{"items":[{"key":"base:stone","name":"石头","category":"block"}]}"#,
        )
        .unwrap();
        orig.add_alias("base:rock", "base:stone").unwrap();
        orig.set_stack_factor(4);
        let id = orig.id("base:rock").unwrap();
        let copy = orig.fresh();
        assert!(Arc::ptr_eq(&orig.table, &copy.table));
        assert_eq!(copy.id("base:stone"), Some(id));
        assert_eq!(copy.id("base:rock"), Some(id));
        assert_eq!(copy.stack_factor(), 1);
        assert_eq!(orig.stack_factor(), 4);
        assert_eq!(copy.max_stack(id), 64);
        assert_eq!(orig.max_stack(id), 256);
    }
}
