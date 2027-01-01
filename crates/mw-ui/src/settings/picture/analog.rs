//! 便携摄像机偏好。用户微调预设时，先复制当前参数到自定义槽。
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TapePrefs {
    /// 0 关闭，1 到 6 为预设，7 为自定义。
    pub mode: u8,
    pub custom: TapeControls,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TapeControls {
    pub gain: u8,
    pub smear: u8,
    pub shot: u8,
    pub dark: u8,
    pub blotches: u8,
    pub columns: u8,
    pub defects: u8,
    pub chroma: u8,
    pub bleed: u8,
    pub blocks: u8,
    pub ringing: u8,
    pub dropout: u8,
    pub interlace: u8,
    pub hz50: bool,
}

const fn camera(
    [gain, smear]: [u8; 2],
    [shot, dark, blotches, columns, defects]: [u8; 5],
    [chroma, bleed, blocks, ringing]: [u8; 4],
    [dropout, interlace]: [u8; 2],
    hz50: bool,
) -> TapeControls {
    TapeControls {
        gain,
        smear,
        shot,
        dark,
        blotches,
        columns,
        defects,
        chroma,
        bleed,
        blocks,
        ringing,
        dropout,
        interlace,
        hz50,
    }
}

const PROFILES: [TapeControls; 6] = [
    camera(
        [12, 32],
        [26, 25, 18, 10, 4],
        [1, 55, 8, 12],
        [10, 64],
        false,
    ),
    camera([18, 60], [35, 33, 20, 18, 9], [1, 44, 0, 4], [4, 50], false),
    camera(
        [78, 42],
        [52, 74, 64, 31, 18],
        [2, 39, 9, 10],
        [7, 42],
        false,
    ),
    camera(
        [14, 18],
        [18, 16, 14, 8, 3],
        [1, 21, 55, 41],
        [13, 75],
        false,
    ),
    camera([6, 9], [10, 8, 6, 4, 1], [2, 10, 25, 20], [3, 33], false),
    camera([15, 28], [24, 23, 18, 9, 3], [2, 43, 21, 25], [9, 88], true),
];

impl TapePrefs {
    pub fn controls(self) -> TapeControls {
        match self.mode {
            1..=6 => PROFILES[usize::from(self.mode - 1)],
            7 => self.custom,
            _ => TapeControls::default(),
        }
    }

    pub(crate) fn edit(&mut self) -> &mut TapeControls {
        self.custom = self.controls();
        self.mode = 7;
        &mut self.custom
    }

    pub(crate) fn clamp(&mut self) {
        if self.mode > 7 {
            self.mode = 0;
        }
        let c = &mut self.custom;
        c.chroma = c.chroma.min(2);
        for v in [
            &mut c.gain,
            &mut c.smear,
            &mut c.shot,
            &mut c.dark,
            &mut c.blotches,
            &mut c.columns,
            &mut c.defects,
            &mut c.bleed,
            &mut c.blocks,
            &mut c.ringing,
            &mut c.dropout,
            &mut c.interlace,
        ] {
            *v = (*v).min(100);
        }
    }
}

impl super::Settings {
    /// 防晕期间去掉时间上跳动的两项，不改玩家保存的预设与参数。
    pub fn shown_tape(&self) -> TapeControls {
        let mut c = self.tape.controls();
        if self.accessibility.comfort {
            c.dropout = 0;
            c.interlace = 0;
        }
        c
    }
}
