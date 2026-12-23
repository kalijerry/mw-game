//! 库网终端用空桶取液体的容器对照表与常量。单机和服务端共用这一份。

/// 空桶物品登记键。
pub const EMPTY_BUCKET: &str = "bucket";

/// 一桶液体的毫升数。
pub const FLUID_BUCKET_ML: u32 = 1_000;

/// 库网液体登记键与对应满桶物品登记键。
///
/// 只收录物品表里实际存在的桶；没有对应桶的液体不能用空桶取出。
pub const FLUID_BUCKETS: [(&str, &str); 5] = [
    ("water", "bucket_water"),
    ("lava", "bucket_lava"),
    ("hydrogen", "bucket_hydrogen"),
    ("oxygen", "bucket_oxygen"),
    ("crude_oil", "bucket_crude_oil"),
];

/// 液体登记键对应的满桶物品登记键。
pub fn fluid_bucket_item(fluid_key: &str) -> Option<&'static str> {
    FLUID_BUCKETS
        .iter()
        .find(|(fluid, _)| *fluid == fluid_key)
        .map(|(_, item)| *item)
}

impl crate::VaultNet {
    /// 正好取出 `qty` 件物品；取不够就放回，返回 `false`。
    pub(crate) fn take_exact(
        &mut self,
        term: mw_world::BlockPos,
        item: &str,
        qty: u32,
        items: &mw_items::ItemRegistry,
    ) -> bool {
        let Some(key) = items.id(item).map(|i| i.0) else {
            return false;
        };
        let n = u64::from(qty);
        match self.take(term, mw_vault::media::Medium::Item, key, n, n) {
            Some(Ok(got)) if got == n => true,
            Some(Ok(got)) => {
                self.put(term, mw_vault::media::Medium::Item, key, got);
                false
            }
            _ => false,
        }
    }

    /// 正好取出 `buckets` 桶液体；不够或不支持装桶时不动库存，返回 `false`。
    pub(crate) fn take_fluid_exact(
        &mut self,
        term: mw_world::BlockPos,
        fluid: &str,
        buckets: u32,
        factory: Option<&mw_factory_host::FactoryState>,
    ) -> bool {
        if fluid_bucket_item(fluid).is_none() {
            return false;
        }
        let Some(key) = factory.and_then(|f| f.industry.shop.fluid_id(fluid)) else {
            return false;
        };
        let ml = u64::from(buckets) * u64::from(FLUID_BUCKET_ML);
        let have = self.stock(term).map_or(0, |s| {
            mw_vault::vault::Stock::total(&s, mw_vault::media::Medium::Fluid, key)
        });
        if have < ml {
            return false;
        }
        match self.take(term, mw_vault::media::Medium::Fluid, key, ml, ml) {
            Some(Ok(got)) if got == ml => true,
            Some(Ok(got)) => {
                self.put(term, mw_vault::media::Medium::Fluid, key, got);
                false
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_known_fluids_to_buckets_and_rejects_unknown() {
        assert_eq!(fluid_bucket_item("water"), Some("bucket_water"));
        assert_eq!(fluid_bucket_item("lava"), Some("bucket_lava"));
        assert_eq!(fluid_bucket_item("hydrogen"), Some("bucket_hydrogen"));
        assert_eq!(fluid_bucket_item("oxygen"), Some("bucket_oxygen"));
        assert_eq!(fluid_bucket_item("crude_oil"), Some("bucket_crude_oil"));
        assert_eq!(fluid_bucket_item("steam"), None);
        assert_eq!(fluid_bucket_item(""), None);
    }
}
