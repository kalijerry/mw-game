//! 炽谐质燃烧发电与防套利核验，接入 `mw-magic::bridge`。
//!
//! 燃料槽容量、单份产热与燃烧上限均取自 `tuning`。输出与时间切分无关：
//! 一次长步长与多次短步长累积的毫单位输出完全一致。

use crate::base_spectra::{base_spectrum, BASE_SPECTRA};
use crate::tuning::{BURNER_ENERGY_PER_HEAT, BURNER_FUEL_CAP, BURNER_MAX_PER_S};
use mw_magic::{check_no_arbitrage, Arbitrage, Burner, Spectrum};
use mw_runtime::sites::{parse, Site};
use std::collections::BTreeMap;
use std::num::NonZeroU64;

/// 燃烧器站点系统与存档域标识。
pub const BURNER_ID: &str = "base:essence_burner_site";

const MILLI: u64 = 1_000;
const SAVE_VERSION: u8 = 1;

/// 一份炽谐质释放的总毫单位能量。
fn unit_milli() -> u64 {
    BURNER_ENERGY_PER_HEAT * MILLI
}

/// 核验给定谐谱表在指定单份产热下不存在“析谐再燃烧”净赚套利。
pub fn verify_no_arbitrage(
    spectra: &BTreeMap<String, Spectrum>,
    gain_per_heat: u64,
) -> Result<(), Vec<Arbitrage>> {
    check_no_arbitrage(spectra, gain_per_heat)
}

/// 核验内置基础材料谐谱表在当前暂定产热下不存在单物品套利。
pub fn verify_base_spectra_no_arbitrage() -> Result<(), Vec<Arbitrage>> {
    let mut map = BTreeMap::new();
    for &(item, _) in BASE_SPECTRA {
        if let Some(spec) = base_spectrum(item) {
            map.insert(item.to_owned(), spec);
        }
    }
    verify_no_arbitrage(&map, BURNER_ENERGY_PER_HEAT)
}

/// 炽谐质燃烧器的只读视图。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BurnerView {
    /// 槽内待烧的炽谐质份数。
    pub heat: u64,
    /// 槽容量上限（份）。
    pub fuel_cap: u64,
    /// 瞬时最大输出功率（单位每秒）。
    pub max_output: u64,
    /// 未来 1 秒内可供给的毫单位能量。
    pub available_1s_milli: u64,
    /// 已释放但尚未抽走的余量（毫单位）。
    pub reserve_milli: u64,
    /// 累计已输出的毫单位能量。
    pub drawn_milli: u64,
    /// 当前请求功率（单位每秒）。
    pub demand_per_s: u64,
}

/// 炽谐质燃烧器站点状态，内部持有 `mw_magic::Burner` 并无损保留毫单位余量。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EssenceBurner {
    burner: Burner,
    reserve_milli: u64,
    drawn_milli: u64,
    demand_per_s: u64,
}

impl Default for EssenceBurner {
    fn default() -> Self {
        Self::new()
    }
}

impl EssenceBurner {
    /// 构造空燃烧器。
    pub fn new() -> Self {
        Self {
            burner: Burner::with_heat(0),
            reserve_milli: 0,
            drawn_milli: 0,
            demand_per_s: 0,
        }
    }

    /// 以指定炽谐质份数构造燃烧器；超过燃料槽上限时返回错误。
    pub fn with_heat(heat: u64) -> Result<Self, String> {
        if heat > BURNER_FUEL_CAP {
            return Err(format!("炽谐质超过燃料上限 {BURNER_FUEL_CAP}"));
        }
        Ok(Self {
            burner: Burner::with_heat(heat),
            reserve_milli: 0,
            drawn_milli: 0,
            demand_per_s: 0,
        })
    }

    /// 装填炽谐质，返回实际装入的份数。
    pub fn feed(&mut self, heat: u64) -> u64 {
        let put = heat.min(BURNER_FUEL_CAP.saturating_sub(self.burner.heat));
        self.burner.heat += put;
        put
    }

    /// 当前理论最大功率（单位每秒）。
    pub fn max_output() -> u64 {
        debug_assert_eq!(
            BURNER_MAX_PER_S * BURNER_ENERGY_PER_HEAT,
            Burner::max_output()
        );
        Burner::max_output()
    }

    /// 给定时间间隔内可提供的毫单位能量。
    pub fn available_milli(&self, dt_ms: u64) -> u64 {
        self.burner.available(dt_ms)
    }

    /// 按指定功率抽能 `dt_ms` 毫秒，返回实际交付的毫单位能量。
    pub fn draw(&mut self, power: u64, dt_ms: u64) -> u64 {
        let got = self.burner.draw(power, dt_ms);
        let unit = unit_milli();
        let mut need = got.saturating_sub(self.reserve_milli);
        self.reserve_milli -= got - need;
        while need > 0 {
            let use_now = need.min(unit);
            self.reserve_milli = unit - use_now;
            need -= use_now;
        }
        self.drawn_milli = self.drawn_milli.saturating_add(got);
        got
    }

    /// 编码为版本化二进制字节。
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(1 + 4 * 8);
        out.push(SAVE_VERSION);
        out.extend(self.burner.heat.to_le_bytes());
        out.extend(self.reserve_milli.to_le_bytes());
        out.extend(self.drawn_milli.to_le_bytes());
        out.extend(self.demand_per_s.to_le_bytes());
        out
    }

    /// 解码并校验燃料上限、余量边界与多余字节，无损还原内部毫单位余量。
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        const BAD: &str = "燃烧器存档无效";
        let [SAVE_VERSION, rest @ ..] = bytes else {
            return Err(BAD.into());
        };
        let (heat_b, rest) = rest.split_first_chunk::<8>().ok_or(BAD)?;
        let (res_b, rest) = rest.split_first_chunk::<8>().ok_or(BAD)?;
        let (drawn_b, rest) = rest.split_first_chunk::<8>().ok_or(BAD)?;
        let (dem_b, tail) = rest.split_first_chunk::<8>().ok_or(BAD)?;
        if !tail.is_empty() {
            return Err(BAD.into());
        }
        let heat = u64::from_le_bytes(*heat_b);
        let reserve_milli = u64::from_le_bytes(*res_b);
        let drawn_milli = u64::from_le_bytes(*drawn_b);
        let demand_per_s = u64::from_le_bytes(*dem_b);
        let unit = unit_milli();
        if heat > BURNER_FUEL_CAP || reserve_milli >= unit || demand_per_s > Self::max_output() {
            return Err(BAD.into());
        }
        let burner = restore_burner(heat, reserve_milli)?;
        Ok(Self {
            burner,
            reserve_milli,
            drawn_milli,
            demand_per_s,
        })
    }

    /// 导出只读视图。
    pub fn view(&self) -> BurnerView {
        BurnerView {
            heat: self.burner.heat,
            fuel_cap: BURNER_FUEL_CAP,
            max_output: Self::max_output(),
            available_1s_milli: self.burner.available(MILLI),
            reserve_milli: self.reserve_milli,
            drawn_milli: self.drawn_milli,
            demand_per_s: self.demand_per_s,
        }
    }
}

/// 借助 `power = 1` 精确消费 `unit - reserve_milli` 毫单位，无损重建私有余量。
fn restore_burner(heat: u64, reserve_milli: u64) -> Result<Burner, String> {
    if reserve_milli == 0 {
        return Ok(Burner::with_heat(heat));
    }
    let unit = unit_milli();
    let consumed = unit - reserve_milli;
    let mut burner = Burner::with_heat(heat.checked_add(1).ok_or("燃烧器存档溢出")?);
    let got = burner.draw(1, consumed);
    if got != consumed || burner.heat != heat {
        return Err("燃烧器余量还原失败".into());
    }
    Ok(burner)
}

impl Site for EssenceBurner {
    const ID: &'static str = BURNER_ID;
    type View = BurnerView;

    fn place(args: &[&str]) -> Result<Self, String> {
        if !args.is_empty() {
            return Err("放置不带参数".into());
        }
        Ok(Self::new())
    }

    fn edit(&mut self, op: &str, args: &[&str]) -> Result<Vec<u8>, String> {
        match (op, args) {
            ("fill", ["heat", n]) => {
                let put = self.feed(parse(n)?);
                Ok(put.to_le_bytes().to_vec())
            }
            ("demand", [p]) => {
                let p: u64 = parse(p)?;
                self.demand_per_s = p.min(Self::max_output());
                Ok(self.demand_per_s.to_le_bytes().to_vec())
            }
            ("draw", [p, dt_ms]) => {
                let got = self.draw(parse(p)?, parse(dt_ms)?);
                Ok(got.to_le_bytes().to_vec())
            }
            _ => Err("不认识的操作或参数".into()),
        }
    }

    fn dismantle(&mut self, _: Option<u64>) -> Result<Vec<u8>, String> {
        Ok(format!("heat={}", self.burner.heat).into_bytes())
    }

    fn delay_ms(&self, _: u64) -> Option<NonZeroU64> {
        let active = self.demand_per_s > 0 && (self.burner.heat > 0 || self.reserve_milli > 0);
        active.then(|| NonZeroU64::new(MILLI)).flatten()
    }

    fn advance(&mut self, from: u64, to: u64, _: u64) -> bool {
        if self.demand_per_s == 0 || to <= from {
            return false;
        }
        self.draw(self.demand_per_s, to - from) > 0
    }

    fn view(&self) -> BurnerView {
        EssenceBurner::view(self)
    }

    fn encode(&self) -> Vec<u8> {
        EssenceBurner::encode(self)
    }

    fn decode(bytes: &[u8]) -> Result<Self, String> {
        EssenceBurner::decode(bytes)
    }
}
