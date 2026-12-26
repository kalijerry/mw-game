//! 工具灯具的控制输入。电路决定是否申请，电网按单灯授权，画面可独立读取灯型。
//! 与灯座相连的装饰光只读信号，不替电网分配功率，也不向装备系统发送命令。

pub use mw_items::tools_floodlights_later::Facing;
use mw_items::tools_floodlights_later::{CEILING_POWER_PER_SEC, FLOODLIGHT_POWER_PER_SEC};

/// 吸顶灯和探照灯的三种光学用途。转动和警示只改变表现。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fixture {
    /// 固定点光。
    Ceiling,
    /// 沿给定方向投光。
    Fixed(Facing),
    /// 绕竖轴扫过四周。
    Rotating,
    /// 黄灯预警，红灯故障。
    Warning {
        /// 满强度的故障信号。
        red: bool,
    },
}

/// 同一游戏时刻的控制输入。不持有时钟或累计耗能。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LampControl {
    /// 灯型与方向。
    pub fixture: Fixture,
    /// 手动总开关。
    pub enabled: bool,
    /// 未接线为 `None`，接线但无信号为 `Some(false)`。
    pub signal: Option<bool>,
    /// 仅对已接入的信号反相，不能绕过总开关或断电。
    pub invert: bool,
}

impl LampControl {
    /// 电路允许的灯型，尚未考虑供电。沿用探照灯的信号规则。
    pub fn requested(self) -> Option<Fixture> {
        mw_items::tools_floodlights_later::lamp_enabled(self.enabled, self.signal, self.invert)
            .then_some(self.fixture)
    }

    /// 申请功率，单位能量每游戏秒。零表示不提交负载。
    pub fn demand(self) -> u64 {
        match self.requested() {
            None => 0,
            Some(Fixture::Ceiling) => u64::from(CEILING_POWER_PER_SEC),
            Some(_) => u64::from(FLOODLIGHT_POWER_PER_SEC),
        }
    }

    /// 只接受这盏灯的实际分配值，不能传总网出力。未获整份功率就关灯。
    pub fn powered(self, granted: u64) -> Option<Fixture> {
        let demand = self.demand();
        (demand > 0 && granted >= demand).then_some(self.fixture)
    }

    /// 按登记的灯生成装备系统的开关命令。只有状态变化才提交，等级不符时禁止点亮。
    /// 拆除时先以授权零关灯，保留既有账目。
    #[cfg(feature = "gear")]
    pub fn switch_command(self, lamp: &mw_mod_gear::LampView, granted: u64) -> Option<String> {
        let tier = if self.fixture == Fixture::Ceiling {
            1
        } else {
            2
        };
        let on = lamp.tier == tier && self.powered(granted).is_some();
        (lamp.on != on).then(|| format!("lamp_switch {} {}", lamp.id, u8::from(on)))
    }
}
