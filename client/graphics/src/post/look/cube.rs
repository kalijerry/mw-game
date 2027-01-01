//! `.cube` 3D LUT 安全解析与三线性采样。限制文件体积、维度与数值边界，
//! 任何畸形、超大或越界输入均返回明确错误，调用方可安全回退至单位表。

use std::fmt;

/// 单个 `.cube` 文本允许的最大字节数（8 MiB）。
pub const MAX_LUT_BYTES: usize = 8 * 1024 * 1024;
/// 3D LUT 允许的最大边长（常见电影调色为 33 或 65）。
pub const MAX_LUT_DIM: usize = 65;

/// `.cube` 解析失败原因。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CubeLutError {
    TooLarge { bytes: usize },
    Unsupported1D,
    InvalidSize { size: String },
    InvalidDomain { line: usize },
    InvalidEntry { line: usize },
    CountMismatch { expected: usize, got: usize },
}

impl fmt::Display for CubeLutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLarge { bytes } => {
                write!(f, "LUT 文件过大：{bytes} 字节（上限 {MAX_LUT_BYTES}）")
            }
            Self::Unsupported1D => write!(f, "暂不支持 1D LUT，请提供 LUT_3D_SIZE 三维表"),
            Self::InvalidSize { size } => {
                write!(f, "LUT_3D_SIZE 非法：{size}（允许 2..={MAX_LUT_DIM}）")
            }
            Self::InvalidDomain { line } => write!(f, "第 {line} 行 DOMAIN_MIN/DOMAIN_MAX 非法"),
            Self::InvalidEntry { line } => write!(f, "第 {line} 行 RGB 数值非法或越界"),
            Self::CountMismatch { expected, got } => {
                write!(f, "LUT 条目数量不匹配：预期 {expected}，实际 {got}")
            }
        }
    }
}

impl std::error::Error for CubeLutError {}

/// 已通过校验的三维查找表，按 R 最快、G 其次、B 最慢排列。
#[derive(Clone, Debug, PartialEq)]
pub struct CubeLut {
    dim: usize,
    domain_min: [f32; 3],
    domain_max: [f32; 3],
    /// 线性存储 `dim^3` 个 RGB 项。
    data: Vec<[f32; 3]>,
}

impl CubeLut {
    /// 2³ 恒等单位表。
    pub fn identity() -> Self {
        let mut data = Vec::with_capacity(8);
        for b in 0..2 {
            for g in 0..2 {
                for r in 0..2 {
                    data.push([r as f32, g as f32, b as f32]);
                }
            }
        }
        Self {
            dim: 2,
            domain_min: [0.0; 3],
            domain_max: [1.0; 3],
            data,
        }
    }

    pub fn dim(&self) -> usize {
        self.dim
    }

    pub fn domain(&self) -> ([f32; 3], [f32; 3]) {
        (self.domain_min, self.domain_max)
    }

    /// 供 CPU 测试与回退校验的三线性采样。
    pub fn sample(&self, rgb: [f32; 3]) -> [f32; 3] {
        let max_idx = (self.dim - 1) as f32;
        let coord = |c: f32, lo: f32, hi: f32| {
            let t = ((c - lo) / (hi - lo)).clamp(0.0, 1.0);
            t * max_idx
        };
        let x = coord(rgb[0], self.domain_min[0], self.domain_max[0]);
        let y = coord(rgb[1], self.domain_min[1], self.domain_max[1]);
        let z = coord(rgb[2], self.domain_min[2], self.domain_max[2]);
        let x0 = x.floor() as usize;
        let y0 = y.floor() as usize;
        let z0 = z.floor() as usize;
        let x1 = (x0 + 1).min(self.dim - 1);
        let y1 = (y0 + 1).min(self.dim - 1);
        let z1 = (z0 + 1).min(self.dim - 1);
        let (fx, fy, fz) = (x - x0 as f32, y - y0 as f32, z - z0 as f32);
        let at = |r: usize, g: usize, b: usize| self.data[(b * self.dim + g) * self.dim + r];
        let lerp = |a: [f32; 3], b: [f32; 3], t: f32| {
            [
                a[0] + (b[0] - a[0]) * t,
                a[1] + (b[1] - a[1]) * t,
                a[2] + (b[2] - a[2]) * t,
            ]
        };
        let c00 = lerp(at(x0, y0, z0), at(x1, y0, z0), fx);
        let c10 = lerp(at(x0, y1, z0), at(x1, y1, z0), fx);
        let c01 = lerp(at(x0, y0, z1), at(x1, y0, z1), fx);
        let c11 = lerp(at(x0, y1, z1), at(x1, y1, z1), fx);
        lerp(lerp(c00, c10, fy), lerp(c01, c11, fy), fz)
    }

    /// 转为上传 `Rgba8Unorm` 3D 贴图所需的紧凑字节（值钳制到 `0..=1`）。
    pub fn to_rgba8(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.data.len() * 4);
        for rgb in &self.data {
            for &c in rgb {
                out.push((c.clamp(0.0, 1.0) * 255.0).round() as u8);
            }
            out.push(255);
        }
        out
    }
}

fn parse_triple(tokens: &[&str], lo: f32, hi: f32) -> Option<[f32; 3]> {
    if tokens.len() != 3 {
        return None;
    }
    let mut out = [0.0; 3];
    for i in 0..3 {
        let v: f32 = tokens[i].parse().ok()?;
        if !v.is_finite() || v < lo || v > hi {
            return None;
        }
        out[i] = v;
    }
    Some(out)
}

/// 严格解析 `.cube` 文本。拒绝超大文件、1D 表、非法维度、重复/反转定义域与越界数值。
pub fn parse_cube_lut(text: &str) -> Result<CubeLut, CubeLutError> {
    if text.len() > MAX_LUT_BYTES {
        return Err(CubeLutError::TooLarge { bytes: text.len() });
    }
    let mut dim: Option<usize> = None;
    let mut domain_min: Option<[f32; 3]> = None;
    let mut domain_max: Option<[f32; 3]> = None;
    let mut data = Vec::new();
    for (idx, raw) in text.lines().enumerate() {
        let line_no = idx + 1;
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let tokens: Vec<&str> = line.split_whitespace().collect();
        match tokens[0] {
            "TITLE" => {}
            "LUT_1D_SIZE" | "LUT_1D_INPUT_RANGE" => return Err(CubeLutError::Unsupported1D),
            "LUT_3D_SIZE" => {
                if dim.is_some() || tokens.len() != 2 {
                    return Err(CubeLutError::InvalidSize {
                        size: line.to_owned(),
                    });
                }
                let n: usize = tokens[1].parse().map_err(|_| CubeLutError::InvalidSize {
                    size: tokens[1].to_owned(),
                })?;
                if !(2..=MAX_LUT_DIM).contains(&n) {
                    return Err(CubeLutError::InvalidSize {
                        size: tokens[1].to_owned(),
                    });
                }
                dim = Some(n);
                data.reserve(n * n * n);
            }
            "DOMAIN_MIN" => {
                if domain_min.is_some() {
                    return Err(CubeLutError::InvalidDomain { line: line_no });
                }
                let v = parse_triple(&tokens[1..], -10.0, 10.0)
                    .ok_or(CubeLutError::InvalidDomain { line: line_no })?;
                domain_min = Some(v);
            }
            "DOMAIN_MAX" => {
                if domain_max.is_some() {
                    return Err(CubeLutError::InvalidDomain { line: line_no });
                }
                let v = parse_triple(&tokens[1..], -10.0, 10.0)
                    .ok_or(CubeLutError::InvalidDomain { line: line_no })?;
                domain_max = Some(v);
            }
            _ => {
                let rgb = parse_triple(&tokens, -2.0, 4.0)
                    .ok_or(CubeLutError::InvalidEntry { line: line_no })?;
                if let Some(n) = dim {
                    if data.len() >= n * n * n {
                        return Err(CubeLutError::CountMismatch {
                            expected: n * n * n,
                            got: data.len() + 1,
                        });
                    }
                }
                data.push(rgb);
            }
        }
    }
    let Some(n) = dim else {
        return Err(CubeLutError::InvalidSize {
            size: "missing".to_owned(),
        });
    };
    let dmin = domain_min.unwrap_or([0.0; 3]);
    let dmax = domain_max.unwrap_or([1.0; 3]);
    for i in 0..3 {
        if dmax[i] <= dmin[i] {
            return Err(CubeLutError::InvalidDomain { line: 0 });
        }
    }
    let expected = n * n * n;
    if data.len() != expected {
        return Err(CubeLutError::CountMismatch {
            expected,
            got: data.len(),
        });
    }
    Ok(CubeLut {
        dim: n,
        domain_min: dmin,
        domain_max: dmax,
        data,
    })
}

/// 解析失败时返回单位表并附带错误信息。
#[cfg(test)]
pub fn load_or_identity(text: &str) -> (CubeLut, Option<CubeLutError>) {
    match parse_cube_lut(text) {
        Ok(lut) => (lut, None),
        Err(err) => (CubeLut::identity(), Some(err)),
    }
}
