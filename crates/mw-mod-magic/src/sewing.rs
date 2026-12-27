//! 缝纫台站点：台上存布和补强板，按页面按钮缝工装外套或工装帽。
//!
//! 用料取自 `mw-gear::magic_fiber_weaving_equipment`：一级只用布，二、三级另加青铜板、
//! 钢板（暂定）。手套没有可穿的部位，暂不做。站点命令：
//! - `store 材料 数量`：收布、青铜板、钢板；
//! - `unload 物品 件数`：宿主把做好的东西搬进出货盘；
//! - `sew jacket|hood 档位`：缝一件，料不够整条拒绝；
//! - `withdraw`：台上的料退回出货盘。

use crate::out_tray::OutTray;
use crate::tuning::SEWING_CAP;
use mw_gear::magic_fiber_weaving_equipment::{cloth_needed, reinforcement, Garment};
use mw_runtime::sites::world_link::Stocked;
use mw_runtime::sites::{parse, Site};
use std::num::NonZeroU64;

/// 站点系统与存档域标识。
pub const SEWING_ID: &str = "base:sewing_site";

/// 缝纫台收的料。
pub const SEWING_MATERIALS: [&str; 3] = ["cloth", "plate_bronze", "plate_steel"];

/// 缝纫台的视图，也是站点状态。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SewingView {
    /// 台上的料，按 [`SEWING_MATERIALS`] 排。
    pub stored: [u32; 3],
    /// 做好或退回、等宿主搬进出货盘的东西。
    pub out: OutTray,
}

fn material(item: &str) -> Option<usize> {
    SEWING_MATERIALS.iter().position(|m| *m == item)
}

impl SewingView {
    fn sew(&mut self, garment: Garment, tier: u8) -> Result<(), String> {
        let cloth = cloth_needed(garment, 1).ok_or("没有这个配方")?;
        let mut left = self.stored;
        let mut take = |i: usize, n: u32| -> Result<(), String> {
            left[i] = left[i]
                .checked_sub(n)
                .ok_or_else(|| format!("{}不够", SEWING_MATERIALS[i]))?;
            Ok(())
        };
        take(0, cloth)?;
        if tier != 1 {
            let (plate, n) = reinforcement(garment, tier).ok_or("没有这个配方")?;
            take(material(plate).ok_or("没有这个配方")?, n)?;
        }
        self.stored = left;
        self.out.add(&format!("{}_t{tier}", garment.key()), 1);
        Ok(())
    }

    fn on_table(&self) -> impl Iterator<Item = (&'static str, u32)> + '_ {
        SEWING_MATERIALS
            .into_iter()
            .zip(self.stored)
            .filter(|(_, n)| *n > 0)
    }
}

impl Stocked for SewingView {
    fn stock(&self) -> Vec<(String, u64)> {
        self.out.stock()
    }

    fn held(&self) -> Vec<(String, u64)> {
        let mut held = self.out.stock();
        held.extend(self.on_table().map(|(m, n)| (m.into(), u64::from(n))));
        held
    }

    fn accepts(&self, item: &str) -> u64 {
        material(item).map_or(0, |i| u64::from(SEWING_CAP.saturating_sub(self.stored[i])))
    }
}

impl Site for SewingView {
    const ID: &'static str = SEWING_ID;
    type View = SewingView;

    fn place(_: &[&str]) -> Result<Self, String> {
        Ok(Self::default())
    }

    fn edit(&mut self, op: &str, args: &[&str]) -> Result<Vec<u8>, String> {
        match (op, args) {
            ("store", [item, n]) => {
                let n: u32 = parse(n)?;
                if u64::from(n) > self.accepts(item) {
                    return Err("缝纫台放不下".into());
                }
                let i = material(item).ok_or("缝纫台不收这个")?;
                self.stored[i] += n;
            }
            ("unload", [item, n]) => self.out.unload(item, parse(n)?)?,
            ("sew", [what, tier]) => {
                let garment = match *what {
                    "jacket" => Garment::Jacket,
                    "hood" => Garment::Hood,
                    "gloves" => Garment::Gloves,
                    _ => return Err("这张台做不了这个".into()),
                };
                self.sew(garment, parse(tier)?)?;
            }
            ("withdraw", []) => {
                for (item, n) in self.on_table().collect::<Vec<_>>() {
                    self.out.add(item, n);
                }
                self.stored = [0; 3];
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
        let [a, b, c] = self.stored;
        format!("{a};{b};{c};{}", self.out.encode()).into_bytes()
    }

    fn decode(bytes: &[u8]) -> Result<Self, String> {
        const BAD: &str = "缝纫台存档无效";
        let text = std::str::from_utf8(bytes).map_err(|_| BAD)?;
        let parts: Vec<&str> = text.split(';').collect();
        let [a, b, c, out] = parts[..] else {
            return Err(BAD.into());
        };
        let mut stored = [0; 3];
        for (slot, s) in stored.iter_mut().zip([a, b, c]) {
            *slot = s.parse().map_err(|_| BAD)?;
            if *slot > SEWING_CAP {
                return Err(BAD.into());
            }
        }
        Ok(Self {
            stored,
            out: OutTray::decode(out).ok_or(BAD)?,
        })
    }
}
