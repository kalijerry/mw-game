//! 灶台站点的存档编码与模块装配。

use crate::kitchen_station::{KitchenView, KITCHEN_SITES_ID, STOVE_BLOCK};
use mw_runtime::sites::{Site, Sites};
use mw_runtime::{BuildError, Builder, Module};
use std::num::NonZeroU64;

/// 一座灶台。
#[derive(Clone, Default)]
pub struct KitchenSite(KitchenView);

impl Site for KitchenSite {
    const ID: &'static str = KITCHEN_SITES_ID;
    type View = KitchenView;
    fn place(_: &[&str]) -> Result<Self, String> {
        Ok(Self::default())
    }
    fn edit(&mut self, op: &str, args: &[&str]) -> Result<Vec<u8>, String> {
        self.0.apply(op, args)?;
        Ok(Vec::new())
    }
    fn delay_ms(&self, _: u64) -> Option<NonZeroU64> {
        None
    }
    fn advance(&mut self, _: u64, _: u64, _: u64) -> bool {
        false
    }
    fn view(&self) -> KitchenView {
        self.0.clone()
    }
    fn encode(&self) -> Vec<u8> {
        let v = &self.0;
        let mut text = format!("k {}\n", v.kind);
        for c in &v.cookware {
            text.push_str(&format!("c {c}\n"));
        }
        for (tag, map) in [("p", &v.pantry), ("o", &v.out)] {
            for (item, n) in map {
                text.push_str(&format!("{tag} {item} {n}\n"));
            }
        }
        text.into_bytes()
    }
    fn decode(bytes: &[u8]) -> Result<Self, String> {
        let bad = || "灶台存档损坏".to_string();
        let mut v = KitchenView::default();
        for line in std::str::from_utf8(bytes).map_err(|_| bad())?.lines() {
            match line.split(' ').collect::<Vec<_>>()[..] {
                ["k", k] => v.kind = k.parse().map_err(|_| bad())?,
                ["c", c] => {
                    v.cookware.insert(c.into());
                }
                [tag @ ("p" | "o"), item, n] => {
                    let map = if tag == "p" {
                        &mut v.pantry
                    } else {
                        &mut v.out
                    };
                    map.insert(item.into(), n.parse().map_err(|_| bad())?);
                }
                _ => return Err(bad()),
            }
        }
        Ok(Self(v))
    }
}

/// 灶台站点模块，供站点宿主装入。
pub struct KitchenSitesModule;

impl Module for KitchenSitesModule {
    fn id(&self) -> &'static str {
        KITCHEN_SITES_ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let reg = b.registry();
        reg.kind("block");
        reg.ids("block", [STOVE_BLOCK.to_string()])?;
        b.system(Sites::<KitchenSite>::new(b.seed()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(site: &mut KitchenSite, line: &str) -> Result<(), String> {
        let mut words = line.split(' ');
        let op = words.next().unwrap();
        site.edit(op, &words.collect::<Vec<_>>()).map(|_| ())
    }

    #[test]
    fn flour_is_milled_and_baked_into_bread_cakes() {
        let mut s = KitchenSite::default();
        assert!(run(&mut s, "cook dish_bake_wheat").is_err());
        for line in [
            "store cookware_board 1",
            "store cookware_earth_oven 1",
            "store produce_wheat 2",
            "prep flour_wheat",
            "prep flour_wheat",
            "cook dish_bake_wheat",
        ] {
            run(&mut s, line).unwrap();
        }
        assert_eq!(s.view().out.get("dish_bake_wheat"), Some(&1));
        assert!(s.view().pantry.is_empty());
        assert!(run(&mut s, "cook dish_bake_wheat").is_err());
        assert!(run(&mut s, "store cookware_board 1").is_err());
        assert!(run(&mut s, "store stone 1").is_err());
        let back = KitchenSite::decode(&s.encode()).unwrap();
        assert_eq!(back.view(), s.view());
    }

    #[test]
    fn the_steamer_and_icebox_open_their_own_kinds() {
        let mut s = KitchenSite::default();
        run(&mut s, "store cookware_icebox 1").unwrap();
        assert_eq!(s.view().kinds(), ["frozen"]);
        run(&mut s, "strip").unwrap();
        assert!(s.view().kinds().is_empty());
        assert_eq!(s.view().out.get("cookware_icebox"), Some(&1));
    }
}
