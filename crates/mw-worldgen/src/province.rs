//! 地貌省分类、出生点外围平静权重与版本化噪声场（盐值段 `0xD00..=0xD06`，`version = 2`）。

use crate::lattice::Layer;

/// 生成器 `v2` 地貌省专用的噪声版本。
const PROV_VERSION: u32 = 2;

/// 盐值：构造起伏场（间距 768，振幅 1000）。
pub const SALT_PROV_TECTONIC: u32 = 0xD00;
/// 盐值：溶蚀场（间距 512，振幅 1000）。
pub const SALT_PROV_KARST: u32 = 0xD01;
/// 盐值：干旱侵蚀场（间距 512，振幅 1000）。
pub const SALT_PROV_ARID: u32 = 0xD02;
/// 盐值：火山海岸场（间距 768，振幅 1000）。
pub const SALT_PROV_VOLCANIC: u32 = 0xD03;
/// 盐值：热泉阶地场（间距 640，振幅 1000）。
pub const SALT_PROV_THERMAL: u32 = 0xD04;
/// 盐值：域扭曲 X 偏移（间距 256，振幅 48）。
pub const SALT_PROV_WARP_X: u32 = 0xD05;
/// 盐值：域扭曲 Z 偏移（间距 256，振幅 48）。
pub const SALT_PROV_WARP_Z: u32 = 0xD06;

/// 原点附近强制保持 [`LandformProvince::Standard`] 的半径（格）。
pub const CALM_NEAR: i64 = 200;
/// 完整切入地貌省权重的过渡外半径（格）。
pub const CALM_FAR: i64 = 600;

/// 1 字节 `repr(u8)` 地貌省编号，按 `256 B` / 瓦片挂入 `columns.rs` 的 `Tile`。
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LandformProvince {
    /// 常规地貌，也是原点平静圈内的默认类型。
    Standard = 0,
    /// 峰林喀斯特。
    KarstTowers = 1,
    /// 台地峡谷。
    MesaSlot = 2,
    /// 雅丹风蚀地。
    YardangField = 3,
    /// 冰蚀幽谷。
    GlacialValley = 4,
    /// 钙华阶地。
    Travertine = 5,
    /// 火山玄武海岸。
    VolcanicCoast = 6,
    /// 冲积平原。
    AlluvialPlain = 7,
}

impl LandformProvince {
    /// 全部地貌省枚举值，按编号升序排列。
    pub const ALL: [Self; 8] = [
        Self::Standard,
        Self::KarstTowers,
        Self::MesaSlot,
        Self::YardangField,
        Self::GlacialValley,
        Self::Travertine,
        Self::VolcanicCoast,
        Self::AlluvialPlain,
    ];
    /// 返回该地貌省在 8 位区块掩码中的位标志。
    pub const fn bit(self) -> u8 {
        1_u8 << (self as u8)
    }
}
/// 某列地貌省采样结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProvinceSample {
    /// 主导地貌省。
    pub province: LandformProvince,
    /// 过渡权重，范围 `0..=1024`。
    pub weight_q10: i64,
}
/// 地貌省只读查询接口。实现必须是纯整数、确定性且线程安全的。
pub trait ProvinceSource: Send + Sync {
    /// 采样 `(x, z)` 处的地貌省及其权重（`0..=1024`）。
    fn sample(&self, seed: i64, x: i64, z: i64) -> ProvinceSample;
    /// 返回以 `(ox, oz)` 为西北角的 16×16 区块列包含的地貌省位掩码。
    fn chunk_mask(&self, seed: i64, ox: i64, oz: i64) -> u8;
}
/// 防溢出的出生点外围平静权重（`<= 200` 为 `0`，`>= 600` 为 `1024`，区间三次平滑）。
pub fn calm_weight(x: i64, z: i64) -> i64 {
    if x.unsigned_abs() > 1024 || z.unsigned_abs() > 1024 {
        return 1024;
    }
    let d = (x * x + z * z).isqrt();
    let t = ((d - CALM_NEAR) * 1024 / (CALM_FAR - CALM_NEAR)).clamp(0, 1024);
    t * t * (3072 - 2 * t) / (1024 * 1024)
}

/// 基于 `v2` 版本化噪声层的默认地貌省分类器。
#[derive(Clone, Copy, Debug, Default)]
pub struct DefaultProvinces;

impl DefaultProvinces {
    const TECTONIC: Layer = Layer::new_versioned(PROV_VERSION, SALT_PROV_TECTONIC, 768, 1000);
    const KARST: Layer = Layer::new_versioned(PROV_VERSION, SALT_PROV_KARST, 512, 1000);
    const ARID: Layer = Layer::new_versioned(PROV_VERSION, SALT_PROV_ARID, 512, 1000);
    const VOLCANIC: Layer = Layer::new_versioned(PROV_VERSION, SALT_PROV_VOLCANIC, 768, 1000);
    const THERMAL: Layer = Layer::new_versioned(PROV_VERSION, SALT_PROV_THERMAL, 640, 1000);
    const WARP_X: Layer = Layer::new_versioned(PROV_VERSION, SALT_PROV_WARP_X, 256, 48);
    const WARP_Z: Layer = Layer::new_versioned(PROV_VERSION, SALT_PROV_WARP_Z, 256, 48);
}

fn q10(value: i64, start: i64, span: i64) -> i64 {
    ((value - start) * 1024 / span).clamp(0, 1024)
}

impl ProvinceSource for DefaultProvinces {
    fn sample(&self, seed: i64, x: i64, z: i64) -> ProvinceSample {
        let calm = calm_weight(x, z);
        if calm == 0 {
            return ProvinceSample {
                province: LandformProvince::Standard,
                weight_q10: 0,
            };
        }
        let wx = x.saturating_add(Self::WARP_X.sample(seed, x, z));
        let wz = z.saturating_add(Self::WARP_Z.sample(seed, x, z));
        let (tec, kar) = (
            Self::TECTONIC.sample(seed, wx, wz),
            Self::KARST.sample(seed, wx, wz),
        );
        let (ari, vol) = (
            Self::ARID.sample(seed, wx, wz),
            Self::VOLCANIC.sample(seed, wx, wz),
        );
        let thr = Self::THERMAL.sample(seed, wx, wz);
        use LandformProvince as P;
        let (province, raw) = if kar > 360 && tec > -100 {
            (P::KarstTowers, q10(kar, 300, 700))
        } else if ari > 420 && tec > 120 {
            (P::MesaSlot, q10(ari, 360, 640))
        } else if ari > 420 {
            (P::YardangField, q10(ari, 360, 640))
        } else if thr > 440 {
            (P::Travertine, q10(thr, 380, 620))
        } else if vol > 380 {
            (P::VolcanicCoast, q10(vol, 320, 680))
        } else if tec < -380 {
            (P::GlacialValley, q10(-tec, 320, 680))
        } else if tec.abs() < 160 {
            (P::AlluvialPlain, q10(160 - tec.abs(), 0, 160))
        } else {
            (P::Standard, 1024)
        };
        ProvinceSample {
            province,
            weight_q10: (raw * calm) / 1024,
        }
    }

    fn chunk_mask(&self, seed: i64, ox: i64, oz: i64) -> u8 {
        let mut mask = 0_u8;
        for dz in 0..crate::access::SIZE {
            for dx in 0..crate::access::SIZE {
                mask |= self.sample(seed, ox + dx, oz + dz).province.bit();
                if mask == u8::MAX {
                    return mask;
                }
            }
        }
        mask
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn province_is_one_byte_and_calm_weight_is_overflow_safe() {
        assert_eq!(std::mem::size_of::<LandformProvince>(), 1);
        assert_eq!((calm_weight(0, 0), calm_weight(CALM_NEAR, 0)), (0, 0));
        assert_eq!(calm_weight(CALM_FAR, 0), 1024);
        assert_eq!(calm_weight(i64::MAX / 2, 0), 1024);
        assert_eq!(calm_weight(i64::MIN, 0), 1024);
        let mut prev = 0;
        for d in CALM_NEAR..=CALM_FAR {
            let w = calm_weight(d, 0);
            assert!((0..=1024).contains(&w) && w >= prev, "d={d}");
            prev = w;
        }
    }

    #[test]
    fn default_provinces_respect_calm_zone_and_chunk_mask() {
        let src = DefaultProvinces;
        let near = src.sample(42, 120, -100);
        assert_eq!(
            (near.province, near.weight_q10),
            (LandformProvince::Standard, 0)
        );
        assert_eq!(src.chunk_mask(42, 0, 0), LandformProvince::Standard.bit());
        let (ox, oz) = (2048, -1536);
        let mask = src.chunk_mask(42, ox, oz);
        assert_ne!(mask, 0);
        for dz in 0..crate::access::SIZE {
            for dx in 0..crate::access::SIZE {
                let s = src.sample(42, ox + dx, oz + dz);
                assert!((0..=1024).contains(&s.weight_q10));
                assert_ne!(mask & s.province.bit(), 0);
            }
        }
    }
}
