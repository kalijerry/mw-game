//! 独立调色台。切换画质、风格预设或临时关闭某一段，均保留具体参数。
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GradePrefs {
    /// 基础、三区、八色、三轮、曲线、分离色调、CDL。
    pub enabled: [bool; 7],
    /// 色温、色调、对比度、轴心、自然饱和度、高光压缩、暗部抬升。除角度外均用百分值。
    pub basic: [i16; 7],
    /// 暗、中、亮各自的色相角与强度。
    pub zones: [[i16; 2]; 3],
    /// 红橙黄绿青蓝紫品红，每色独立调偏转角、饱和度和明度。
    pub hsl: [[i16; 3]; 8],
    /// 提升、伽马、增益，每轮按总量、红、绿、蓝排列。
    pub levels: [[i16; 4]; 3],
    /// 输入 0、10、25、50、75、90、100 时的输出。
    pub curve: [i16; 7],
    /// 暗、亮各自的色相角与强度。
    pub split: [[i16; 2]; 2],
    /// 斜率、偏移与幂，各按红、绿、蓝排列。
    pub cdl: [[i16; 3]; 3],
    pub saturation: i16,
    /// 记住分色、四路轮、CDL 各自上次编辑的通道。
    pub band: u8,
    pub level_channel: u8,
    pub cdl_channel: u8,
}

impl Default for GradePrefs {
    fn default() -> Self {
        Self {
            enabled: [true; 7],
            basic: [0, 0, 100, 18, 0, 0, 0],
            zones: [[0; 2]; 3],
            hsl: [[0; 3]; 8],
            levels: [[0; 4], [100; 4], [100; 4]],
            curve: [0, 10, 25, 50, 75, 90, 100],
            split: [[0; 2]; 2],
            cdl: [[100; 3], [0; 3], [100; 3]],
            saturation: 100,
            band: 0,
            level_channel: 0,
            cdl_channel: 0,
        }
    }
}

impl GradePrefs {
    pub fn is_neutral(&self) -> bool {
        let neutral = Self::default();
        let has_color = |v: &[i16; 2]| v[1] != 0;
        let mut base = self.basic;
        if base[2] == 100 {
            base[3] = neutral.basic[3];
        }
        let active = [
            base != neutral.basic,
            self.zones.iter().any(has_color),
            self.hsl != neutral.hsl,
            self.levels != neutral.levels,
            self.curve != neutral.curve,
            self.split.iter().any(has_color),
            self.cdl != neutral.cdl || self.saturation != neutral.saturation,
        ];
        !active
            .into_iter()
            .zip(self.enabled)
            .any(|(used, on)| used && on)
    }

    pub(super) fn clamp(&mut self) {
        self.band = self.band.min(7);
        self.level_channel = self.level_channel.min(3);
        self.cdl_channel = self.cdl_channel.min(2);
        let signed = |v: i16| v.clamp(-100, 100);
        let scale = |v: i16| v.clamp(10, 200);
        let [temp, tint, contrast, pivot, vib, compression, lift] = self.basic;
        self.basic = [
            signed(temp),
            signed(tint),
            contrast.clamp(25, 200),
            pivot.clamp(1, 100),
            signed(vib),
            compression.clamp(0, 100),
            signed(lift),
        ];
        for [hue, weight] in self.zones.iter_mut().chain(&mut self.split) {
            *hue = (*hue).clamp(0, 359);
            *weight = (*weight).clamp(0, 100);
        }
        for [h, s, l] in &mut self.hsl {
            *h = (*h).clamp(-180, 180);
            *s = signed(*s);
            *l = signed(*l);
        }
        self.levels[0] = self.levels[0].map(signed);
        self.levels[1] = self.levels[1].map(scale);
        self.levels[2] = self.levels[2].map(scale);
        let mut floor = 0;
        for v in &mut self.curve {
            *v = (*v).clamp(floor, 100);
            floor = *v;
        }
        self.cdl[0] = self.cdl[0].map(|v| v.clamp(0, 200));
        self.cdl[1] = self.cdl[1].map(signed);
        self.cdl[2] = self.cdl[2].map(scale);
        self.saturation = self.saturation.clamp(0, 200);
    }
}
