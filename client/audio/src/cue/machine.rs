//! 机器干活的几类动静。每一类是一个单独的声音，有自己的名字，方便单独调。

/// 哪一类动静。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MachineNoise {
    /// 一下一下地砸。
    Press,
    /// 转。
    Turn,
    /// 来回晃、推拉。
    Shake,
    /// 低低的嗡声。
    Hum,
}

impl MachineNoise {
    /// 全部几类。
    pub const ALL: [Self; 4] = [Self::Press, Self::Turn, Self::Shake, Self::Hum];

    /// 音效名的后半段。
    pub fn key(self) -> &'static str {
        match self {
            Self::Press => "press",
            Self::Turn => "turn",
            Self::Shake => "shake",
            Self::Hum => "hum",
        }
    }

    /// 给玩家看的中文名。
    pub fn name(self) -> &'static str {
        match self {
            Self::Press => "机器锻打声",
            Self::Turn => "机器转动声",
            Self::Shake => "机器往复声",
            Self::Hum => "机器嗡鸣声",
        }
    }
}
