//! 七段调色台。保留整数参数，只有设置改变时才展开成合成着色器的常量。
mod curve;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GradeSettings {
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
}

impl Default for GradeSettings {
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
        }
    }
}

/// 每行一个 vec4，与着色器 Grade 的成员顺序一致。
pub(super) type Uniform = [[f32; 4]; 27];

impl GradeSettings {
    pub(super) fn mask(&self) -> u32 {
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
        let mut mask = 0;
        for (i, on) in active.into_iter().enumerate() {
            if on && self.enabled[i] {
                mask |= 1 << i;
            }
        }
        mask
    }

    pub(super) fn uniform(&self) -> Uniform {
        let mut out = [[0.; 4]; 27];
        let [temp, tint, contrast, pivot, vib, compression, lift] = self.basic;
        let signed = |v: i16| pct(v, -100, 100);
        let (t, g) = (signed(temp) * 0.24, signed(tint) * 0.12);
        out[0] = [1. + t + g, 1. - g, 1. - t + g, self.mask() as f32];
        out[1] = [
            pct(contrast, 25, 200),
            pct(pivot, 1, 100),
            signed(vib),
            pct(compression, 0, 100),
        ];
        out[2..5].copy_from_slice(&self.zones.map(wheel));
        out[2][3] = signed(lift) * 0.12;
        out[5..13].copy_from_slice(&self.hsl.map(|[h, s, l]| {
            [
                f32::from(h.clamp(-180, 180)) / 360.,
                signed(s),
                signed(l),
                0.,
            ]
        }));
        let [low, mid, high] = self.levels;
        let scale = |v: i16| pct(v, 10, 200);
        for i in 0..3 {
            out[13][i] = (signed(low[0]) + signed(low[i + 1])) * 0.5;
            out[14][i] = 1. / (scale(mid[0]) * scale(mid[i + 1]));
            out[15][i] = scale(high[0]) * scale(high[i + 1]);
            out[24][i] = pct(self.cdl[0][i], 0, 200);
            out[25][i] = signed(self.cdl[1][i]);
            out[26][i] = scale(self.cdl[2][i]);
        }
        out[16..22].copy_from_slice(&curve::coefficients(self.curve));
        out[22..24].copy_from_slice(&self.split.map(wheel));
        out[26][3] = pct(self.saturation, 0, 200);
        out
    }
}

fn pct(value: i16, min: i16, max: i16) -> f32 {
    f32::from(value.clamp(min, max)) / 100.
}

/// 将色轮极坐标转成亮度为零的色度方向，省去逐像素的色相换算。
fn wheel([angle, amount]: [i16; 2]) -> [f32; 4] {
    let hue = f32::from(angle.rem_euclid(360)) / 60.;
    let [r, g, b] =
        [0., 4., 2.].map(|offset| (((hue + offset) % 6. - 3.).abs() - 1.).clamp(0., 1.));
    let y = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    let weight = pct(amount, 0, 100);
    [(r - y) * weight, (g - y) * weight, (b - y) * weight, 0.]
}

#[cfg(test)]
mod tests;
