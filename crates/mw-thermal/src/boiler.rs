//! 燃煤锅炉（小锅炉与砖砌锅炉）和基础蒸汽机的整数推进模型。

use crate::{bounded, Ml, Mu, Units};
mod save;

/// 锅炉规格参数。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BoilerSpec {
    /// 满热度额定产汽速率，单位毫升/秒。
    pub rated_ml_s: u64,
    /// 燃料热转汽效率，单位百分比。
    pub efficiency_pct: u64,
    /// 单块火箱的燃料热功率上限，单位毫热/毫秒。
    pub heat_cap: u64,
    /// 火箱数量（小锅炉为 1，砖砌锅炉为 2 至 9）。
    pub boxes: u32,
}
/// 小锅炉预设规格：1 块火箱，额定产汽 20 毫升/秒，效率 50%。
pub const SMALL_BOILER: BoilerSpec = BoilerSpec {
    rated_ml_s: 20,
    efficiency_pct: 50,
    heat_cap: 20,
    boxes: 1,
};
/// 构造砖砌锅炉规格；火箱数 `boxes` 会被夹紧到 `2..=9`。
pub fn brick_boiler(boxes: u32) -> BoilerSpec {
    let boxes = boxes.clamp(2, 9);
    BoilerSpec {
        rated_ml_s: 60 * u64::from(boxes),
        efficiency_pct: 75,
        heat_cap: 40,
        boxes,
    }
}

// One half-nanoliter is one part in two billion of a milliliter.
const ML: u128 = 2_000_000_000;
const HOT: u32 = 1_000_000;
/// 可变状态的锅炉实例，内部以半纳升精度保留蒸汽与燃料余量。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Boiler {
    spec: BoilerSpec,
    heat_ppm: u32,
    steam: u64,
    credit: u64,
    saved: u64,
    warm_loss: u128,
}
/// 锅炉单次推进的外部输入约束。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BoilerIo {
    /// 上游供水速率，单位毫升/秒。
    pub water_ml_s: u64,
    /// 下游可接收蒸汽的剩余容量，单位毫升。
    pub steam_room_ml: u64,
    /// 下游请求的产汽速率，单位毫升/秒。
    pub steam_wanted_ml_s: u64,
    /// 本步可用燃料热量，单位毫热。
    pub fuel_mheat: u64,
}
/// 锅炉单次推进的输出结果。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BoilerOut {
    /// 本步对外产出的整数蒸汽量，单位毫升。
    pub steam_ml: u64,
    /// 本步消耗的整数水量，单位毫升。
    pub water_used_ml: u64,
    /// 本步实际消耗的燃料热量，单位毫热。
    pub fuel_used_mheat: u64,
    /// 推进结束后的热度，单位百万分比（满热为 `1_000_000`）。
    pub heat_ppm: u32,
}

impl Boiler {
    /// 按预设规格新建冷态锅炉；未知规格会触发 panic。
    pub fn new(spec: BoilerSpec) -> Self {
        assert!(
            spec == SMALL_BOILER || spec == brick_boiler(spec.boxes),
            "unknown boiler preset"
        );
        Self {
            spec,
            heat_ppm: 0,
            steam: 0,
            credit: 0,
            saved: 0,
            warm_loss: 0,
        }
    }
    /// 当前热度，单位千分比（满热为 `1000`）。
    pub fn heat_permille(&self) -> u32 {
        self.heat_ppm / 1000
    }
    /// 因节流或停汽累计节省的燃料热量，单位毫热。
    pub fn saved_by_throttle_mheat(&self) -> u64 {
        self.saved
    }
    /// 升温阶段累计折损的蒸汽量，向下取整为毫升。
    pub fn lost_to_warmup_ml(&self) -> u64 {
        bounded(self.warm_loss / ML)
    }
    /// 升温阶段累计折损的蒸汽量，单位半纳升（1 毫升 = 2_000_000_000 半纳升）。
    pub fn warm_loss_half_nl(&self) -> u128 {
        self.warm_loss
    }
    /// 内部尚未凑满 1 毫升的蒸汽余量，单位半纳升。
    pub fn steam_half_nl(&self) -> u64 {
        self.steam
    }
    /// 满热状态下已烧燃料尚未折算成蒸汽的余量，单位半纳升。
    pub fn credit_half_nl(&self) -> u64 {
        self.credit
    }
    fn fuel_rate(&self) -> u64 {
        self.spec.heat_cap * u64::from(self.spec.boxes)
    }
    fn yield_per_mheat(&self) -> u64 {
        40_000 * self.spec.efficiency_pct
    }

    // Integral of rated * heat until it intersects the supply/withdrawal
    // ceiling. Each one-ms trapezoid is individually capped at that ceiling.
    fn warm(&self, ms: u64, flow: u64) -> u128 {
        let rate = self.spec.rated_ml_s;
        let start = u64::from(self.heat_ppm);
        let cutoff = flow * 1_000_000 / rate;
        let t = ms.min((cutoff.saturating_sub(start) + 5) / 10);
        let mut total = rate * t * (2 * start + 10 * t) + (ms - t) * flow * 2_000_000;
        // Cooling can leave the temperature 5 ppm below the last grid point.
        if start + ms * 10 > 1_000_000 && flow == rate {
            total -= rate * 5
        }
        u128::from(total)
    }

    fn warming(&mut self, dt: u64, flow: u64, room: u128, fuel: u64) -> (u64, u128, u64) {
        let rate = self.fuel_rate();
        let mut end = dt
            .min(u64::from(HOT - self.heat_ppm).div_ceil(10))
            .min(fuel.div_ceil(rate));
        if self.warm(end, flow) >= room {
            let mut lo = 1;
            while lo < end {
                let mid = lo + (end - lo) / 2;
                if self.warm(mid, flow) >= room {
                    end = mid
                } else {
                    lo = mid + 1
                }
            }
        }
        let before = self.warm(end - 1, flow);
        let final_ml = self.warm(end, flow) - before;
        let mut last = (fuel - (end - 1) * rate).min(rate);
        if final_ml > 0 {
            last = last.min(bounded(
                ((room - before) * u128::from(rate)).div_ceil(final_ml),
            ));
        }
        let amount = room.min(before + final_ml * u128::from(last) / u128::from(rate));
        let burnt = (end - 1) * rate + last;
        self.warm_loss = self
            .warm_loss
            .saturating_add(u128::from(burnt) * u128::from(self.yield_per_mheat()) - amount);
        self.heat_ppm = HOT.min(self.heat_ppm + 10 * end as u32);
        (end, amount, burnt)
    }

    /// 推进 `dt_ms` 毫秒并返回本步蒸汽、耗水、耗燃料与结束热度。
    pub fn advance(&mut self, mut dt_ms: u64, io: &BoilerIo) -> BoilerOut {
        let mut out = BoilerOut::default();
        let flow = io
            .water_ml_s
            .min(io.steam_wanted_ml_s)
            .min(self.spec.rated_ml_s);
        let mut room = (u128::from(io.steam_room_ml) * ML).saturating_sub(u128::from(self.steam));
        let mut produced = u128::from(self.steam);
        let mut fuel = io.fuel_mheat;
        if dt_ms > 0 && self.heat_ppm < HOT && room > 0 && flow > 0 && fuel > 0 {
            let (dt, amount, burnt) = self.warming(dt_ms, flow, room, fuel);
            produced += amount;
            room -= amount;
            fuel -= burnt;
            dt_ms -= dt;
        }
        if dt_ms > 0 && self.heat_ppm == HOT && room > 0 && flow > 0 {
            let per_ms = u128::from(flow) * 2_000_000;
            let unit = u128::from(self.yield_per_mheat());
            let available = u128::from(fuel) * unit + u128::from(self.credit);
            let amount = room.min(available).min(per_ms * u128::from(dt_ms));
            let dt = amount.div_ceil(per_ms) as u64;
            let burnt = amount
                .saturating_sub(u128::from(self.credit))
                .div_ceil(unit);
            self.credit = (u128::from(self.credit) + burnt * unit - amount) as u64;
            fuel -= burnt as u64;
            self.saved = self.saved.saturating_add(bounded(
                u128::from(dt) * u128::from(self.fuel_rate()) - burnt,
            ));
            produced += amount;
            room -= amount;
            dt_ms -= dt;
        }
        if dt_ms > 0 {
            if flow == 0 || room == 0 {
                self.saved = self
                    .saved
                    .saturating_add(self.fuel_rate().saturating_mul(dt_ms));
            }
            self.heat_ppm = self
                .heat_ppm
                .saturating_sub((dt_ms.min(200_000) * 5) as u32);
        }
        self.steam = (produced % ML) as u64;
        out.steam_ml = (produced / ML) as u64;
        out.water_used_ml = out.steam_ml;
        out.heat_ppm = self.heat_ppm;
        out.fuel_used_mheat = io.fuel_mheat - fuel;
        out
    }
}

/// A starter engine accepts up to 40 ml per second. Partial milliliters
/// already admitted remain available across pauses.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SteamEngine {
    pub(super) credit_mu: Mu,
}
impl SteamEngine {
    /// 推进 `dt_ms` 毫秒：负载上限为 10 单位/秒，每毫升蒸汽折合 250 毫单位；返回 `(产出毫单位, 消耗蒸汽毫升)`。
    pub fn advance(&mut self, dt_ms: u64, load: Units, steam_ml: Ml) -> (Mu, Ml) {
        let energy = (dt_ms.saturating_mul(load.min(10)))
            .min(steam_ml.saturating_mul(250).saturating_add(self.credit_mu));
        let used = energy.saturating_sub(self.credit_mu).div_ceil(250);
        self.credit_mu =
            (u128::from(self.credit_mu) + u128::from(used) * 250 - u128::from(energy)) as u64;
        (energy, used)
    }
}
