//! 工业蜂场的环境模块：增产、延寿、调温、调湿、循环。规则在 `mw_husbandry::Mods`。
//!
//! 调温调湿不分方向：装上后自动把蜂场气候往在位蜂王的适宜值挪一档。

use mw_genome::{Dec, Enc};
use mw_husbandry::Mods;

/// 装了哪些环境模块。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Fitted {
    pub(crate) yield_n: u8,
    pub(crate) life: bool,
    pub(crate) temp: bool,
    pub(crate) humid: bool,
    pub(crate) looped: bool,
}

/// 命令与物品里用的模块名。
pub(crate) const NAMES: [&str; 5] = ["yield", "life", "temp", "humid", "loop"];

impl Fitted {
    /// 按气候差 `(温, 湿)` 定调节方向；没装的那一项不动。
    pub(crate) fn mods(&self, toward: (i8, i8)) -> Mods {
        Mods {
            yield_n: self.yield_n,
            life: self.life,
            temp: if self.temp { toward.0.signum() } else { 0 },
            humid: if self.humid { toward.1.signum() } else { 0 },
            looped: self.looped,
        }
    }
    /// 追加功率按装了几件算，和方向无关。
    pub(crate) fn power_w(&self) -> u32 {
        self.mods((1, 1)).power_w()
    }
    /// 装一件；槽位不够或重复时不改变任何东西。
    pub(crate) fn add(&mut self, name: &str) -> Result<(), String> {
        let mut next = *self;
        let once = |flag: &mut bool| {
            if *flag {
                return Err("已经装了这种模块".to_owned());
            }
            *flag = true;
            Ok(())
        };
        match name {
            "yield" => next.yield_n += 1,
            "life" => once(&mut next.life)?,
            "temp" => once(&mut next.temp)?,
            "humid" => once(&mut next.humid)?,
            "loop" => once(&mut next.looped)?,
            _ => return Err("未知蜂场模块".into()),
        }
        next.mods((1, 1))
            .validate()
            .map_err(|_| "模块槽装不下".to_owned())?;
        *self = next;
        Ok(())
    }
    /// 卸一件。
    pub(crate) fn remove(&mut self, name: &str) -> Result<(), String> {
        let off = |flag: &mut bool| std::mem::take(flag);
        let had = match name {
            "yield" if self.yield_n > 0 => {
                self.yield_n -= 1;
                true
            }
            "life" => off(&mut self.life),
            "temp" => off(&mut self.temp),
            "humid" => off(&mut self.humid),
            "loop" => off(&mut self.looped),
            _ => false,
        };
        had.then_some(()).ok_or_else(|| "未装该模块".into())
    }
    /// 已装模块的物品标识，增产模块按件数重复。
    pub(crate) fn ids(&self) -> Vec<String> {
        let counts = [
            self.yield_n,
            u8::from(self.life),
            u8::from(self.temp),
            u8::from(self.humid),
            u8::from(self.looped),
        ];
        NAMES
            .iter()
            .zip(counts)
            .flat_map(|(name, n)| {
                std::iter::repeat_n(format!("base:apiary_module_{name}"), n.into())
            })
            .collect()
    }
    pub(crate) fn encode(&self, e: &mut Enc) {
        let flags = [self.life, self.temp, self.humid, self.looped];
        e.u8(self.yield_n);
        for f in flags {
            e.u8(u8::from(f));
        }
    }
    pub(crate) fn decode(d: &mut Dec<'_>) -> Result<Self, String> {
        let yield_n = d.u8()?;
        let mut flag = || match d.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err("蜂场模块标志错误".to_owned()),
        };
        let out = Self {
            yield_n,
            life: flag()?,
            temp: flag()?,
            humid: flag()?,
            looped: flag()?,
        };
        out.mods((1, 1)).validate()?;
        Ok(out)
    }
}
