//! 只给准星信息卡用的内容：机器自带小储罐，和储能柜的电量。
//!
//! 小储罐随 [`crate::MachineWindow`] 下发；储能柜没有机器窗口，单独走一种只读编码，
//! 和机器、管件、储罐窗口一样靠首字节区分。

use crate::industry::Industry;
use crate::FactoryState;
use mw_world::BlockPos;

/// 首字节标记。
const TAG: u8 = b'E';
const LINE_TAG: u8 = b'L';
const COOLING_TAG: u8 = b'Q';
const QUARRY_TAG: u8 = b'M';

/// 机器自带的一个小储罐。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SideTank {
    /// 是不是输出罐。
    pub output: bool,
    /// 液体登记键（不带 `base:` 前缀）；空罐为空串。
    pub fluid: String,
    /// 现量，毫升。
    pub amount: u32,
    /// 容量，毫升。
    pub capacity: u32,
}

impl Industry {
    /// `pos` 处机器的小储罐，输入在前；不是机器为空。
    pub fn side_tanks(&self, pos: BlockPos) -> Vec<SideTank> {
        let raw = self.read_machine(pos, |m| {
            let sides = [(false, &m.tanks_in), (true, &m.tanks_out)];
            let mut out = Vec::new();
            for (output, list) in sides {
                for t in list {
                    let t = t.read().unwrap_or_else(|e| e.into_inner());
                    let fluid = t.contents().map(|(f, _)| f);
                    out.push((output, fluid, t.amount(), t.capacity()));
                }
            }
            out
        });
        raw.unwrap_or_default()
            .into_iter()
            .map(|(output, fluid, amount, capacity)| SideTank {
                output,
                fluid: fluid
                    .and_then(|f| self.fluid_key(f))
                    .unwrap_or_default()
                    .to_owned(),
                amount,
                capacity,
            })
            .collect()
    }
}

/// 储能柜的电量与充放电功率。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StorageCard {
    /// 现存电量（毫单位）。
    pub stored: u64,
    /// 容量（毫单位）。
    pub capacity: u64,
    /// 充电功率。
    pub charge_rate: u64,
    /// 放电功率。
    pub discharge_rate: u64,
}

impl StorageCard {
    /// 这段字节是不是储能柜内容。
    pub fn is_storage(bytes: &[u8]) -> bool {
        bytes.first() == Some(&TAG)
    }

    /// 编码为规范小端字节。
    pub fn encode(&self) -> Vec<u8> {
        let mut out = vec![TAG];
        let values = [
            self.stored,
            self.capacity,
            self.charge_rate,
            self.discharge_rate,
        ];
        out.extend(values.iter().flat_map(|v| v.to_le_bytes()));
        out
    }

    /// 解码并拒绝错误标记与长度不符。
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        if !Self::is_storage(bytes) || bytes.len() != 33 {
            return Err("不是储能柜内容".into());
        }
        let at = |i: usize| {
            let mut v = [0; 8];
            v.copy_from_slice(&bytes[1 + i * 8..9 + i * 8]);
            u64::from_le_bytes(v)
        };
        Ok(Self {
            stored: at(0),
            capacity: at(1),
            charge_rate: at(2),
            discharge_rate: at(3),
        })
    }
}

impl FactoryState {
    /// `pos` 处储能柜的内容；那里不是储能柜为 `None`。
    pub fn storage_card(&self, pos: BlockPos) -> Option<StorageCard> {
        let s = self.industry.storage_status(pos)?;
        Some(StorageCard {
            stored: s.stored,
            capacity: s.capacity,
            charge_rate: s.charge_rate,
            discharge_rate: s.discharge_rate,
        })
    }
}

/// 限产中的采石机缺什么。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QuarryCard {
    /// 缺通风。
    pub no_fan: bool,
    /// 缺排水。
    pub no_pump: bool,
}

impl QuarryCard {
    /// 这段字节是不是采石机内容。
    pub fn is_quarry(bytes: &[u8]) -> bool {
        bytes.len() == 2 && bytes[0] == QUARRY_TAG
    }

    /// 编码为规范字节。
    pub fn encode(&self) -> Vec<u8> {
        vec![
            QUARRY_TAG,
            u8::from(self.no_fan) | (u8::from(self.no_pump) << 1),
        ]
    }

    /// 解码并拒绝错误标记、长度和空的缺项。
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        match bytes {
            [QUARRY_TAG, flags @ 1..=3] => Ok(Self {
                no_fan: flags & 1 != 0,
                no_pump: flags & 2 != 0,
            }),
            _ => Err("不是采石机内容".into()),
        }
    }
}

/// 长交流母线还能带多少。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LineCard {
    /// 连通的节数。
    pub length: u64,
    /// 现在的可用容量，单位每秒。
    pub capacity: u64,
    /// 额定容量。
    pub rated: u64,
}

impl LineCard {
    /// 这段字节是不是母线内容。
    pub fn is_line(bytes: &[u8]) -> bool {
        bytes.first() == Some(&LINE_TAG)
    }

    /// 编码为规范小端字节。
    pub fn encode(&self) -> Vec<u8> {
        let mut out = vec![LINE_TAG];
        let values = [self.length, self.capacity, self.rated];
        out.extend(values.iter().flat_map(|v| v.to_le_bytes()));
        out
    }

    /// 解码并拒绝错误标记与长度不符。
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        if !Self::is_line(bytes) || bytes.len() != 25 {
            return Err("不是母线内容".into());
        }
        let at = |i: usize| {
            let mut v = [0; 8];
            v.copy_from_slice(&bytes[1 + i * 8..9 + i * 8]);
            u64::from_le_bytes(v)
        };
        Ok(Self {
            length: at(0),
            capacity: at(1),
            rated: at(2),
        })
    }
}

impl FactoryState {
    /// `pos` 处过长而降容的母线；没有降容为 `None`。
    pub fn line_card(&self, pos: BlockPos) -> Option<LineCard> {
        let run = self.industry.shop.factory.cables.long_bus_run(pos)?;
        Some(LineCard {
            length: run.length as u64,
            capacity: run.capacity,
            rated: run.rated,
        })
    }

    /// 按版本规则关掉矿井的分层限产和房柱法。
    pub fn set_simple_mining(&mut self, simple: bool) {
        self.industry.conveyor.set_simple_mining(simple);
    }

    /// `pos` 处因缺设备而限产的采石机；不缺为 `None`。
    pub fn quarry_card(&self, pos: BlockPos) -> Option<QuarryCard> {
        let (fan, pump) = self.industry.conveyor.mine_lack(pos)?;
        Some(QuarryCard {
            no_fan: fan,
            no_pump: pump,
        })
    }

    /// 按版本规则开关长母线降容。
    pub fn set_flat_busbars(&mut self, flat: bool) {
        self.industry.shop.factory.cables.set_flat_busbars(flat);
    }
}

/// 变流柜或逆变站带了多少、散热带得动多少。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CoolingCard {
    /// 是逆变站（按光伏板数）。
    pub station: bool,
    /// 现在带的数目。
    pub load: u64,
    /// 散热带得动的数目。
    pub capacity: u64,
}

impl CoolingCard {
    /// 这段字节是不是散热读数。
    pub fn is_cooling(bytes: &[u8]) -> bool {
        bytes.first() == Some(&COOLING_TAG)
    }

    /// 编码为规范小端字节。
    pub fn encode(&self) -> Vec<u8> {
        let mut out = vec![COOLING_TAG, u8::from(self.station)];
        out.extend(self.load.to_le_bytes());
        out.extend(self.capacity.to_le_bytes());
        out
    }

    /// 解码并拒绝错误标记与长度不符。
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        if !Self::is_cooling(bytes) || bytes.len() != 18 || bytes[1] > 1 {
            return Err("不是散热读数".into());
        }
        let at = |i: usize| {
            let mut v = [0; 8];
            v.copy_from_slice(&bytes[i..i + 8]);
            u64::from_le_bytes(v)
        };
        Ok(Self {
            station: bytes[1] == 1,
            load: at(2),
            capacity: at(10),
        })
    }
}

impl FactoryState {
    /// `pos` 处变流柜或逆变站的散热读数。
    pub fn cooling_card(&self, pos: BlockPos) -> Option<CoolingCard> {
        let c = self.industry.shop.factory.cables.cooling_at(pos)?;
        Some(CoolingCard {
            station: c.station,
            load: c.load as u64,
            capacity: c.capacity as u64,
        })
    }
}
