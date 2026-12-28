//! 库存资源键：按种类记数的地方（库网）用一个数认一种物品，带附加数据的另算一种。
//!
//! 不带数据的物品，资源键就是物品编号。带数据的（用过的工具、附魔装备等）按
//! “物品 + 数据”登记一个高位置 1 的变体键，同样内容永远是同一个键，不同内容分开记数。
//! 变体键只在本份注册表内有效；存档和网络传资源名（`物品键#数据键=十六进制;…`）。

use crate::data::ItemData;
use crate::item::{ItemId, ItemRegistry, ItemStack};
use crate::save::{hex, unhex};

/// 变体键的标记位。
const VARIANT: u32 = 1 << 31;
/// 资源名的长度上限。数据再多的物品不进库存，留在原处。
pub const MAX_RESOURCE_NAME: usize = 512;

/// 这个资源键是不是带附加数据的变体。
pub fn is_variant(key: u32) -> bool {
    key & VARIANT != 0
}

/// 拼出资源名。`data` 须按数据键升序给出。
pub fn resource_name_of<'a>(
    item: &str,
    data: impl IntoIterator<Item = (&'a str, &'a [u8])>,
) -> String {
    let mut out = item.to_owned();
    let mut sep = '#';
    for (key, value) in data {
        out.push(sep);
        out.push_str(key);
        out.push('=');
        out.push_str(&hex(value));
        sep = ';';
    }
    out
}

/// 把资源名拆成物品键和附加数据；格式不对时为 `None`。
pub fn split_resource_name(name: &str) -> Option<(&str, ItemData)> {
    let Some((item, rest)) = name.split_once('#') else {
        return Some((name, ItemData::new()));
    };
    let mut data = ItemData::new();
    for part in rest.split(';') {
        let (key, value) = part.split_once('=')?;
        data.insert(key.to_owned(), unhex(value)?);
    }
    Some((item, data))
}

impl ItemRegistry {
    /// 这堆物品按哪个资源键记数。数据太大或不认识时为 `None`，这样的物品不能按种类记数。
    pub fn resource_key(&self, stack: ItemStack) -> Option<u32> {
        let Some(id) = stack.data else {
            return Some(stack.item.0);
        };
        let data = self.try_item_data(id)?;
        let extra: usize = data.iter().map(|(k, v)| k.len() + 2 + v.len() * 2).sum();
        if self.get(stack.item).key.len() + extra > MAX_RESOURCE_NAME {
            return None;
        }
        Some(VARIANT | self.data_table().variant(stack.item, id))
    }

    /// 把另一份物品表 `from` 里的堆换成本表的：编号相同，附加数据的句柄要重新登记。
    pub fn adopt(&self, mut stack: ItemStack, from: &ItemRegistry) -> ItemStack {
        stack.data = stack
            .data
            .and_then(|d| from.try_item_data(d))
            .and_then(|d| self.intern_data((*d).clone()));
        stack
    }

    /// 资源键对应的一件物品。
    pub fn resource_stack(&self, key: u32) -> Option<ItemStack> {
        if key & VARIANT == 0 {
            return ((key as usize) < self.len()).then(|| ItemStack::new(ItemId(key), 1));
        }
        let (item, data) = self.data_table().variant_at(key & !VARIANT)?;
        let mut stack = ItemStack::new(item, 1);
        stack.data = Some(data);
        Some(stack)
    }

    /// 资源键的稳定名称，用于存档和网络。
    pub fn resource_name(&self, key: u32) -> Option<String> {
        let stack = self.resource_stack(key)?;
        let item = &self.get(stack.item).key;
        let data = stack.data.map(|d| self.item_data(d));
        let pairs = data.iter().flat_map(|d| d.iter());
        Some(resource_name_of(
            item,
            pairs.map(|(k, v)| (k.as_str(), v.as_slice())),
        ))
    }

    /// 按资源名找资源键。
    pub fn resource_id(&self, name: &str) -> Option<u32> {
        if name.len() > MAX_RESOURCE_NAME {
            return None;
        }
        let (item, data) = split_resource_name(name)?;
        let mut stack = ItemStack::new(self.id(item)?, 1);
        stack.data = self.intern_data(data);
        self.resource_key(stack)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn items() -> ItemRegistry {
        ItemRegistry::from_json(
            r#"{"items":[{"key":"pick","name":"镐","category":"tool","max_stack":1}]}"#,
        )
        .unwrap()
    }

    #[test]
    fn same_contents_are_one_key_and_names_carry_the_data_across_registries() {
        let here = items();
        let plain = ItemStack::new(here.id("pick").unwrap(), 1);
        assert_eq!(here.resource_key(plain), Some(plain.item.0));
        let worn = here.with_entry(plain, "tool.wear", Some(vec![3, 0]));
        let worn = here.with_entry(worn, "tag", Some(vec![255]));
        let key = here.resource_key(worn).unwrap();
        assert!(is_variant(key));
        assert_eq!(here.resource_key(worn), Some(key));
        let name = here.resource_name(key).unwrap();
        assert_eq!(name, "pick#tag=ff;tool.wear=0300");
        let there = items();
        let other = there.resource_id(&name).unwrap();
        assert_eq!(there.resource_name(other), Some(name));
        assert_eq!(there.resource_id("pick#tag=zz"), None);
        let data = there.resource_stack(other).unwrap().data.unwrap();
        assert_eq!(there.item_data(data).len(), 2);
    }

    #[test]
    fn data_too_large_for_a_name_is_not_counted() {
        let items = items();
        let plain = ItemStack::new(items.id("pick").unwrap(), 1);
        let huge = items.with_entry(plain, "blob", Some(vec![0; MAX_RESOURCE_NAME]));
        assert_eq!(items.resource_key(huge), None);
    }
}
