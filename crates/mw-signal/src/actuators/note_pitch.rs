//! 音符盒音高规则：0..=24 半音步进、频率倍率与八度音名查询。

/// 音符盒音高：0..=24 半音步进，覆盖两个完整八度。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NotePitch(u8);

const PITCH_CLASSES: [&str; 12] = [
    "F#", "G", "G#", "A", "A#", "B", "C", "C#", "D", "D#", "E", "F",
];

const NOTE_NAMES: [&str; 25] = [
    "F#3", "G3", "G#3", "A3", "A#3", "B3", "C4", "C#4", "D4", "D#4", "E4", "F4", "F#4", "G4",
    "G#4", "A4", "A#4", "B4", "C5", "C#5", "D5", "D#5", "E5", "F5", "F#5",
];

impl NotePitch {
    /// 最小半音值。
    pub const MIN: u8 = 0;
    /// 最大半音值。
    pub const MAX: u8 = 24;

    /// 从半音值构造，超出 `0..=24` 返回 `None`。
    pub const fn new(semitone: u8) -> Option<Self> {
        if semitone <= Self::MAX {
            Some(Self(semitone))
        } else {
            None
        }
    }

    /// 从半音值构造，超出范围时钳制到 `0..=24`。
    pub const fn from_clamped(semitone: u8) -> Self {
        Self(if semitone > Self::MAX {
            Self::MAX
        } else {
            semitone
        })
    }

    /// 获取半音数值（0..=24）。
    pub const fn value(self) -> u8 {
        self.0
    }

    /// 向上步进一个半音；到达 24 后回绕到 0。
    pub const fn next(self) -> Self {
        Self(if self.0 >= Self::MAX {
            Self::MIN
        } else {
            self.0 + 1
        })
    }

    /// 向下步进一个半音；到达 0 后回绕到 24。
    pub const fn prev(self) -> Self {
        Self(if self.0 == Self::MIN {
            Self::MAX
        } else {
            self.0 - 1
        })
    }

    /// 相对中心音（半音 12，即 F#4）的频率倍率：0 为 0.5，12 为 1.0，24 为 2.0。
    pub fn freq_ratio(self) -> f64 {
        2.0_f64.powf((f64::from(self.0) - 12.0) / 12.0)
    }

    /// 不含八度数字的音名（如 `"F#"`、`"C"`）。
    pub const fn pitch_class(self) -> &'static str {
        PITCH_CLASSES[(self.0 % 12) as usize]
    }

    /// 所在八度编号（0..=5 为 3，6..=17 为 4，18..=24 为 5）。
    pub const fn octave(self) -> u8 {
        if self.0 < 6 {
            3
        } else if self.0 < 18 {
            4
        } else {
            5
        }
    }

    /// 带八度编号的完整音名（如 `"F#3"`、`"F#4"`、`"F#5"`）。
    pub const fn note_name(self) -> &'static str {
        NOTE_NAMES[self.0 as usize]
    }
}
