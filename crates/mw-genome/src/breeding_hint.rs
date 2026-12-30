//! 温湿育种提示与开花条件提示的确定性编解码。
//!
//! 复用 [`Window`] 与 [`Climate`] 计算使当前环境落入目标窗口所需的
//! 最小温湿度平移建议，并提供带完整边界校验的二进制编解码。

use crate::{validate_bio_id, AtlasCodecError, Climate, Dec, Enc, EnvMiss, Window};

/// 环境温度等级上限（与 [`Climate::shifted`] 一致）。
pub const MAX_TEMP_LEVEL: u8 = 4;

/// 环境湿度等级上限（与 [`Climate::shifted`] 一致）。
pub const MAX_HUMID_LEVEL: u8 = 2;

/// 育种提示二进制魔数。
pub const BREEDING_HINT_MAGIC: [u8; 4] = *b"MWBH";

/// 育种提示格式版本。
pub const BREEDING_HINT_VERSION: u8 = 1;

/// 校验温湿度窗口参数是否在有效等级区间内。
pub fn validate_window(window: Window) -> Result<(), AtlasCodecError> {
    if window.temp > MAX_TEMP_LEVEL
        || window.humid > MAX_HUMID_LEVEL
        || window.temp_tol > MAX_TEMP_LEVEL
        || window.humid_tol > MAX_HUMID_LEVEL
    {
        return Err(AtlasCodecError::InvalidWindow(window));
    }
    Ok(())
}

/// 单条物种育种提示记录（适宜温湿度窗口及可选伴生/开花方块）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BreedingHint {
    /// 物种 ID。
    pub species_id: String,
    /// 适宜温湿度窗口。
    pub window: Window,
    /// 必需的开花/伴生方块 ID（若有）。
    pub bloom_block: Option<String>,
    /// 开花/伴生方块检测半径；无方块要求时必须为 `0`。
    pub bloom_radius: u8,
}

impl BreedingHint {
    /// 构造并校验一条育种提示。
    pub fn new(
        species_id: impl Into<String>,
        window: Window,
        bloom_block: Option<String>,
        bloom_radius: u8,
    ) -> Result<Self, AtlasCodecError> {
        let hint = Self {
            species_id: species_id.into(),
            window,
            bloom_block,
            bloom_radius,
        };
        hint.validate()?;
        Ok(hint)
    }

    /// 校验物种 ID、温湿度窗口与开花方块/半径的一致性。
    pub fn validate(&self) -> Result<(), AtlasCodecError> {
        validate_bio_id(&self.species_id)?;
        validate_window(self.window)?;
        match &self.bloom_block {
            Some(block) => {
                validate_bio_id(block)?;
                if self.bloom_radius == 0 {
                    return Err(AtlasCodecError::InvalidBloomCondition {
                        block: Some(block.clone()),
                        radius: 0,
                    });
                }
            }
            None => {
                if self.bloom_radius != 0 {
                    return Err(AtlasCodecError::InvalidBloomCondition {
                        block: None,
                        radius: self.bloom_radius,
                    });
                }
            }
        }
        Ok(())
    }

    /// 评估当前温湿度相对本提示窗口的缺口与最小调节建议。
    pub fn evaluate_climate(&self, current: Climate) -> ClimateShiftHint {
        compute_climate_shift(self.window, current)
    }
}

/// 使当前温湿度落入目标窗口所需的最小平移建议。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClimateShiftHint {
    /// 当前环境是否已处于目标窗口内。
    pub in_range: bool,
    /// 复用 [`Window::check`] 得出的全部温湿度缺项。
    pub misses: Vec<EnvMiss>,
    /// 建议施加的温度等级平移（正值升温、负值降温）。
    pub temp_delta: i8,
    /// 建议施加的湿度等级平移（正值加湿、负值除湿）。
    pub humid_delta: i8,
    /// 应用建议平移后的目标温湿度。
    pub target_climate: Climate,
}

/// 计算将 `current` 调入 `window` 所需的最小温湿度平移。
pub fn compute_climate_shift(window: Window, current: Climate) -> ClimateShiftHint {
    let clamped = Climate {
        temp: current.temp.min(MAX_TEMP_LEVEL),
        humid: current.humid.min(MAX_HUMID_LEVEL),
    };
    let t_min = window
        .temp
        .saturating_sub(window.temp_tol)
        .min(MAX_TEMP_LEVEL);
    let t_max = window
        .temp
        .saturating_add(window.temp_tol)
        .min(MAX_TEMP_LEVEL);
    let h_min = window
        .humid
        .saturating_sub(window.humid_tol)
        .min(MAX_HUMID_LEVEL);
    let h_max = window
        .humid
        .saturating_add(window.humid_tol)
        .min(MAX_HUMID_LEVEL);

    let temp_delta = if clamped.temp < t_min {
        (t_min - clamped.temp) as i8
    } else if clamped.temp > t_max {
        -((clamped.temp - t_max) as i8)
    } else {
        0
    };
    let humid_delta = if clamped.humid < h_min {
        (h_min - clamped.humid) as i8
    } else if clamped.humid > h_max {
        -((clamped.humid - h_max) as i8)
    } else {
        0
    };

    let misses = match window.check(clamped) {
        Ok(()) => Vec::new(),
        Err(m) => m,
    };
    let target_climate = clamped.shifted(temp_delta, humid_delta);
    ClimateShiftHint {
        in_range: misses.is_empty(),
        misses,
        temp_delta,
        humid_delta,
        target_climate,
    }
}

/// 将育种提示编码为规范二进制字节流。
pub fn encode_breeding_hint(hint: &BreedingHint) -> Result<Vec<u8>, AtlasCodecError> {
    hint.validate()?;
    let mut enc = Enc::new();
    for b in BREEDING_HINT_MAGIC {
        enc.u8(b);
    }
    enc.u8(BREEDING_HINT_VERSION)
        .str(&hint.species_id)
        .u8(hint.window.temp)
        .u8(hint.window.temp_tol)
        .u8(hint.window.humid)
        .u8(hint.window.humid_tol);
    match &hint.bloom_block {
        Some(block) => {
            enc.u8(1).str(block).u8(hint.bloom_radius);
        }
        None => {
            enc.u8(0);
        }
    }
    Ok(enc.finish())
}

/// 从二进制字节流解码育种提示，并严格校验所有字段与尾部边界。
pub fn decode_breeding_hint(bytes: &[u8]) -> Result<BreedingHint, AtlasCodecError> {
    let mut dec = Dec::new(bytes);
    let magic = [
        dec.u8().map_err(AtlasCodecError::Wire)?,
        dec.u8().map_err(AtlasCodecError::Wire)?,
        dec.u8().map_err(AtlasCodecError::Wire)?,
        dec.u8().map_err(AtlasCodecError::Wire)?,
    ];
    if magic != BREEDING_HINT_MAGIC {
        return Err(AtlasCodecError::BadMagic);
    }
    let version = dec.u8().map_err(AtlasCodecError::Wire)?;
    if version != BREEDING_HINT_VERSION {
        return Err(AtlasCodecError::UnknownVersion(version));
    }
    let species_id = dec.str().map_err(AtlasCodecError::Wire)?.to_owned();
    let window = Window {
        temp: dec.u8().map_err(AtlasCodecError::Wire)?,
        temp_tol: dec.u8().map_err(AtlasCodecError::Wire)?,
        humid: dec.u8().map_err(AtlasCodecError::Wire)?,
        humid_tol: dec.u8().map_err(AtlasCodecError::Wire)?,
    };
    let (bloom_block, bloom_radius) = match dec.u8().map_err(AtlasCodecError::Wire)? {
        0 => (None, 0),
        1 => (
            Some(dec.str().map_err(AtlasCodecError::Wire)?.to_owned()),
            dec.u8().map_err(AtlasCodecError::Wire)?,
        ),
        other => return Err(AtlasCodecError::InvalidTag(other)),
    };
    dec.finish().map_err(AtlasCodecError::Wire)?;
    BreedingHint::new(species_id, window, bloom_block, bloom_radius)
}
