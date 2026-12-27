//! 大型汽轮机的运转：控制器里放叶轮，进汽口给蒸汽，冷凝水出口收水，能量走发电口。
//!
//! 蒸汽与效率的账全在 `mw_thermal::Turbine`（整数毫升账本，零头留在设备里），这里只做口与存档：
//! 叶轮是控制器输入里的物品，装上时消耗一件，磨损到寿命后再装下一件；进汽阀取叶轮的默认设定 F。
//! 一次推进里的出力上限取发电口合计与缓冲空位折算的较小者，缓冲满了就不进汽。

use crate::device::{Device, Ids, Run, Supply};
use crate::grand_turbine::steam_stall;
use crate::ports::{Ports, Role};
use crate::status::Stall;
use mw_thermal::power_large_turbines::{
    clamp_valve_ml_s, rotor_for, turbine_with, valve_default_ml_s, valve_max_ml_s, ROTOR_IDS,
};
use mw_thermal::{Turbine, TurbineIo};

/// 叶轮物品键（不带 `base:` 前缀），与 `ROTOR_IDS` 同序，能级升序。
pub const ROTOR_KEYS: [&str; 5] = [
    "turbine_rotor_iron",
    "turbine_rotor_steel",
    "turbine_rotor_titanium",
    "turbine_rotor_refractory",
    "turbine_rotor_superalloy",
];

/// 整体叶轮：和高温合金叶轮同一套性能，磨坏后换不了叶片。
const BLISK_KEY: &str = "turbine_rotor_blisk";
/// 整体叶轮在存档里的序号；排在 [`ROTOR_KEYS`] 之后。
const BLISK: u8 = 5;
/// 最高一级叶轮磨坏后退回的旧件：装配的、整体的。
const WORN_KEYS: [&str; 2] = ["turbine_rotor_superalloy_worn", "turbine_rotor_blisk_worn"];
/// 控制器出料格每种旧件放得下几件。
const WORN_CAP: u32 = 4;

/// 序号对应的叶轮预设 id。
fn preset(idx: u8) -> &'static str {
    ROTOR_IDS[usize::from(idx.min(4))].0
}

/// 控制器新接上时开的格子：每种叶轮进料一件，旧件出料几件。
pub(crate) fn open_controller(pos: mw_world::BlockPos, ports: &Ports, ids: &Ids) {
    ports.at(pos, |m| {
        for key in ROTOR_KEYS.iter().chain([&BLISK_KEY]) {
            if let Some(item) = ids.item(key) {
                m.input.set_capacity(item, 1);
            }
        }
        for item in WORN_KEYS.iter().filter_map(|key| ids.item(key)) {
            m.output.set_capacity(item, WORN_CAP);
        }
    });
}

/// 大型汽轮机的状态。
#[derive(Clone, Debug, Default)]
pub struct SteamTurbine {
    /// 当前装着的叶轮序号（`ROTOR_KEYS` 里的位置）与汽轮机账本。
    fitted: Option<(u8, Turbine)>,
    /// 手动设定的进汽阀（毫升/秒），运转时按当前叶轮上限截断；`None` 用叶轮默认。
    valve: Option<u64>,
}

impl SteamTurbine {
    /// 新机，没装叶轮。
    pub fn new() -> Self {
        Self::default()
    }

    /// 读回 [`Device::save`] 的字节。
    ///
    /// 带进汽阀设定的存档以 2 开头加八字节阀值，其后是不带设定时的格式。
    pub fn restore(bytes: &[u8]) -> Option<Self> {
        if bytes.first() == Some(&2) {
            let valve = u64::from_le_bytes(bytes.get(1..9)?.try_into().ok()?);
            let mut t = Self::restore(bytes.get(9..)?)?;
            t.valve = Some(valve);
            return Some(t);
        }
        match *bytes.first()? {
            0 if bytes.len() == 1 => Some(Self::default()),
            1 => {
                let idx = *bytes.get(1)?;
                let t = Turbine::decode(bytes.get(2..)?).ok()?;
                (idx <= BLISK).then_some(Self {
                    fitted: Some((idx, t)),
                    valve: None,
                })
            }
            _ => None,
        }
    }

    /// 当前叶轮序号与已转毫秒，测试与界面读。
    pub fn rotor(&self) -> Option<(u8, u64)> {
        self.fitted.as_ref().map(|(i, t)| (*i, t.run_ms()))
    }

    /// 没装叶轮或叶轮磨光时，从控制器里取一件最高能级的叶轮装上。换下的最高一级旧叶轮
    /// 退回控制器出料格；出料格满着就先不换，旧叶轮接着转，不会凭空没了。
    fn fit(&mut self, r: &Run<'_>) {
        let old = self.fitted.as_ref().map(|(i, t)| (*i, t.worn()));
        if old.is_some_and(|(_, worn)| !worn) {
            return;
        }
        let back = match old {
            Some((4, _)) => r.ids.item(WORN_KEYS[0]),
            Some((BLISK, _)) => r.ids.item(WORN_KEYS[1]),
            _ => None,
        };
        if back.is_some_and(|item| r.ports.item_space(Role::Controller, item) == 0) {
            return;
        }
        let spares = [(BLISK, BLISK_KEY)].into_iter().chain(
            (0..ROTOR_KEYS.len())
                .rev()
                .map(|i| (i as u8, ROTOR_KEYS[i])),
        );
        for (idx, key) in spares {
            let Some(item) = r.ids.item(key) else {
                continue;
            };
            if r.ports.take_items(Role::Controller, item, 1) == 1 {
                if let Some(back) = back {
                    r.ports.put_items(Role::Controller, back, 1);
                }
                self.fitted = turbine_with(preset(idx)).map(|t| (idx, t));
                return;
            }
        }
    }
}

impl Device for SteamTurbine {
    fn run(&mut self, r: Run<'_>) -> Supply {
        if r.dt_ms == 0 {
            return Supply::Fuel(0);
        }
        self.fit(&r);
        let (Some((idx, t)), Some(steam), Some(water)) = (
            self.fitted.as_mut(),
            r.ids.fluid("steam"),
            r.ids.fluid("water"),
        ) else {
            return Supply::Fuel(0);
        };
        let valve = rotor_for(preset(*idx)).map_or(0, |rotor| {
            self.valve
                .map_or_else(|| valve_default_ml_s(rotor), |v| clamp_valve_ml_s(rotor, v))
        });
        let load = (r.room_mu / r.dt_ms).min(r.cap);
        let io = TurbineIo {
            valve_ml_s: valve,
            steam_in_tank_ml: u64::from(r.ports.fluid_in(Role::SteamIn, steam)),
            upstream_ml_s: 0,
            load_units_s: load,
            port_cap: r.cap,
            water_room_ml: u64::from(r.ports.fluid_space(Role::Condensate, water)),
        };
        let out = t.advance(r.dt_ms, &io);
        r.ports.drain_fluid(
            Role::SteamIn,
            steam,
            u32::try_from(out.steam_used_ml).unwrap_or(u32::MAX),
        );
        r.ports.fill_fluid(
            Role::Condensate,
            water,
            u32::try_from(out.water_out_ml).unwrap_or(u32::MAX),
        );
        Supply::Fuel(out.energy_mu.min(r.room_mu))
    }

    fn set_valve(&mut self, ml_s: u64) -> bool {
        self.valve = Some(ml_s);
        true
    }

    fn valve(&self) -> Option<u64> {
        self.valve
    }

    fn valve_range(&self) -> Option<(u64, u64, u64)> {
        let (idx, _) = self.fitted.as_ref()?;
        let rotor = rotor_for(preset(*idx))?;
        let default = valve_default_ml_s(rotor);
        let now = self.valve.map_or(default, |v| clamp_valve_ml_s(rotor, v));
        Some((now, default, valve_max_ml_s(rotor)))
    }

    fn stall(&self, ports: &Ports, ids: &Ids) -> Option<Stall> {
        match &self.fitted {
            Some((_, t)) if !t.worn() => {
                steam_stall(self.valve_range().map_or(0, |v| v.0), ports, ids)
            }
            _ => Some(Stall::NoRotor),
        }
    }

    fn save(&self) -> Vec<u8> {
        let mut v = match self.valve {
            Some(ml_s) => [&[2u8][..], &ml_s.to_le_bytes()].concat(),
            None => Vec::new(),
        };
        match &self.fitted {
            None => v.push(0),
            Some((i, t)) => {
                v.extend([1, *i]);
                v.extend(t.encode());
            }
        }
        v
    }
}

#[cfg(test)]
#[path = "turbine_wear_tests.rs"]
mod wear_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_roundtrips_and_rejects_garbage() {
        let bare = SteamTurbine::new();
        assert_eq!(bare.save(), vec![0]);
        assert!(SteamTurbine::restore(&[0]).is_some_and(|t| t.rotor().is_none()));
        let fitted = SteamTurbine {
            fitted: turbine_with("base:turbine_rotor_steel").map(|t| (1, t)),
            valve: None,
        };
        let back = SteamTurbine::restore(&fitted.save()).unwrap();
        assert_eq!(back.rotor(), Some((1, 0)));
        let mut set = fitted.clone();
        assert!(set.set_valve(123));
        let back = SteamTurbine::restore(&set.save()).unwrap();
        assert_eq!((back.valve(), back.rotor()), (Some(123), Some((1, 0))));
        assert!(SteamTurbine::restore(&[2, 1, 2]).is_none());
        assert!(SteamTurbine::restore(&[1, 9]).is_none());
        assert!(SteamTurbine::restore(&[]).is_none());
    }
}
