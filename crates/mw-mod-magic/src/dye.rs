//! 染色缸站点：缸里有水和染料，放进地毯就换成染料的颜色。
//!
//! 只耗染料与水、不耗谐质（`magic_fiber_weaving_equipment` 分片，提议）。布没有分色的物品，
//! 眼下只给地毯染色。一桶水够染 8 条、一份染料染一条（暂定）。站点命令：
//! - `store 物品 数量`：收水桶、染料、地毯，水倒进缸后空桶进出货盘；
//! - `unload 物品 件数`：宿主把东西搬进出货盘；
//! - `withdraw`：缸里的染料与地毯退回出货盘（水留在缸里）。

use crate::out_tray::OutTray;
use mw_runtime::sites::world_link::Stocked;
use mw_runtime::sites::{parse, Site};
use std::num::NonZeroU64;

/// 站点系统与存档域标识。
pub const DYE_ID: &str = "base:dye_site";

/// 能染的颜色，染料与地毯按颜色名一一对应。
pub const DYE_COLORS: [&str; 8] = [
    "white", "black", "red", "orange", "yellow", "green", "blue", "purple",
];

const WATER_PER_BUCKET: u32 = 8;
const WATER_CAP: u32 = 32;
const PILE_CAP: u32 = 64;

/// 一堆同色的东西：[`DYE_COLORS`] 的下标与件数。
type Pile = Option<(u8, u32)>;

/// 染色缸的视图，也是站点状态。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DyeView {
    /// 缸里的水还够染几条。
    pub water: u32,
    /// 缸里的染料。
    pub dye: Pile,
    /// 等着染的地毯。
    pub carpet: Pile,
    /// 做好或退回、等宿主搬进出货盘的东西。
    pub out: OutTray,
}

/// 物品名里的颜色词：紫色染料在物品表里叫 violet，紫色地毯叫 purple。
fn word(prefix: &str, color: &'static str) -> &'static str {
    match (prefix, color) {
        ("dye_", "purple") => "violet",
        _ => color,
    }
}

fn color(item: &str, prefix: &str) -> Option<u8> {
    let name = item.strip_prefix(prefix)?;
    let i = DYE_COLORS.iter().position(|c| word(prefix, c) == name)?;
    u8::try_from(i).ok()
}

/// 缸里这种颜色对应的物品名，`prefix` 是 `dye_` 或 `carpet_`。
pub fn dye_item(prefix: &str, color: u8) -> String {
    format!("{prefix}{}", word(prefix, DYE_COLORS[usize::from(color)]))
}

fn room(pile: Pile, color: u8) -> u64 {
    match pile {
        Some((held, _)) if held != color => 0,
        pile => u64::from(PILE_CAP.saturating_sub(pile.map_or(0, |p| p.1))),
    }
}

fn less(pile: Pile, n: u32) -> Pile {
    pile.and_then(|(c, have)| (have > n).then(|| (c, have - n)))
}

impl DyeView {
    fn run(&mut self) {
        let (Some((dye, dyes)), Some((carpet, carpets))) = (self.dye, self.carpet) else {
            return;
        };
        if dye == carpet {
            return;
        }
        let n = dyes.min(carpets).min(self.water);
        self.water -= n;
        self.dye = less(self.dye, n);
        self.carpet = less(self.carpet, n);
        self.out.add(&dye_item("carpet_", dye), n);
    }

    fn piles(&self) -> impl Iterator<Item = (String, u64)> + '_ {
        [("dye_", self.dye), ("carpet_", self.carpet)]
            .into_iter()
            .filter_map(|(p, pile)| pile.map(|(c, n)| (dye_item(p, c), u64::from(n))))
    }
}

impl Stocked for DyeView {
    fn stock(&self) -> Vec<(String, u64)> {
        self.out.stock()
    }

    fn held(&self) -> Vec<(String, u64)> {
        let mut held = self.out.stock();
        held.extend(self.piles());
        held
    }

    fn accepts(&self, item: &str) -> u64 {
        if item == "bucket_water" {
            return u64::from((WATER_CAP - self.water) / WATER_PER_BUCKET);
        }
        if let Some(c) = color(item, "dye_") {
            return room(self.dye, c);
        }
        color(item, "carpet_").map_or(0, |c| room(self.carpet, c))
    }
}

impl Site for DyeView {
    const ID: &'static str = DYE_ID;
    type View = DyeView;

    fn place(_: &[&str]) -> Result<Self, String> {
        Ok(Self::default())
    }

    fn edit(&mut self, op: &str, args: &[&str]) -> Result<Vec<u8>, String> {
        match (op, args) {
            ("store", [item, n]) => {
                let n: u32 = parse(n)?;
                if u64::from(n) > self.accepts(item) {
                    return Err("染色缸放不下".into());
                }
                let add = |pile: Pile, c| Some((c, pile.map_or(0, |p| p.1) + n));
                if *item == "bucket_water" {
                    self.water += n * WATER_PER_BUCKET;
                    self.out.add("bucket", n);
                } else if let Some(c) = color(item, "dye_") {
                    self.dye = add(self.dye, c).filter(|p| p.1 > 0);
                } else if let Some(c) = color(item, "carpet_") {
                    self.carpet = add(self.carpet, c).filter(|p| p.1 > 0);
                }
                self.run();
            }
            ("unload", [item, n]) => self.out.unload(item, parse(n)?)?,
            ("withdraw", []) => {
                for (item, n) in self.piles().collect::<Vec<_>>() {
                    self.out.add(&item, u32::try_from(n).unwrap_or(u32::MAX));
                }
                self.dye = None;
                self.carpet = None;
            }
            _ => return Err("不认识的操作或参数".into()),
        }
        Ok(Vec::new())
    }

    fn delay_ms(&self, _: u64) -> Option<NonZeroU64> {
        None
    }

    fn advance(&mut self, _: u64, _: u64, _: u64) -> bool {
        false
    }

    fn view(&self) -> Self {
        self.clone()
    }

    fn encode(&self) -> Vec<u8> {
        let pile = |p: Pile| p.map_or((0, 0), |(c, n)| (c, n));
        let ((dc, dn), (cc, cn)) = (pile(self.dye), pile(self.carpet));
        let out = self.out.encode();
        format!("{};{dc};{dn};{cc};{cn};{out}", self.water).into_bytes()
    }

    fn decode(bytes: &[u8]) -> Result<Self, String> {
        const BAD: &str = "染色缸存档无效";
        let text = std::str::from_utf8(bytes).map_err(|_| BAD)?;
        let parts: Vec<&str> = text.split(';').collect();
        let [water, dc, dn, cc, cn, out] = parts[..] else {
            return Err(BAD.into());
        };
        let num = |s: &str| s.parse::<u32>().map_err(|_| BAD.to_owned());
        let pile = |c: u32, n: u32| -> Result<Pile, String> {
            if c as usize >= DYE_COLORS.len() || n > PILE_CAP {
                return Err(BAD.into());
            }
            Ok((n > 0).then_some((c as u8, n)))
        };
        let water = num(water)?;
        if water > WATER_CAP {
            return Err(BAD.into());
        }
        Ok(Self {
            water,
            dye: pile(num(dc)?, num(dn)?)?,
            carpet: pile(num(cc)?, num(cn)?)?,
            out: OutTray::decode(out).ok_or(BAD)?,
        })
    }
}

#[cfg(test)]
mod item_names {
    #[test]
    fn purple_dye_is_the_violet_item() {
        let purple = 7;
        assert_eq!(super::dye_item("dye_", purple), "dye_violet");
        assert_eq!(super::dye_item("carpet_", purple), "carpet_purple");
        assert_eq!(super::color("dye_violet", "dye_"), Some(purple));
    }
}
