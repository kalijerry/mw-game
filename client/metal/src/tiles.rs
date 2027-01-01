//! 方块纹理数组（`TileSet`）与 macOS 原生 `MTLTextureType::Type2DArray` 上传。
//!
//! 每层为相同边长的方形 RGBA8 字节（sRGB 编码，按 `RGBA8Unorm` 直接采样，与
//! `mw-graphics` 的 `TileArray` 一致）。上传时自动在 CPU 侧生成完整 mipmap 链。

mod scene;

/// CPU 侧方块纹理层集合。所有图层共享同一正方形边长 `size`。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TileSet {
    /// 单层贴图边长（像素，须 `> 0`）。
    pub size: u32,
    /// 各层像素数据（行优先 RGBA8，每层长度须为 `size * size * 4`）。
    pub layers: Vec<Vec<u8>>,
}

impl TileSet {
    /// 构造自定义方块纹理集合。
    pub fn new(size: u32, layers: Vec<Vec<u8>>) -> Self {
        Self { size, layers }
    }

    /// 生成确定性的纯色/微噪点占位纹理集，便于无资源包的测试与预览使用。
    pub fn placeholder(count: usize) -> Self {
        let size = 16u32;
        let layers = (0..count)
            .map(|i| {
                let h = (i as u32).wrapping_mul(2_654_435_761);
                let base = [
                    90 + ((h >> 8) & 0x7f) as u8,
                    90 + ((h >> 16) & 0x7f) as u8,
                    90 + ((h >> 24) & 0x7f) as u8,
                ];
                (0..size * size)
                    .flat_map(|p| {
                        let n = ((p.wrapping_mul(40_503) >> 3) & 7) as u8;
                        [
                            base[0].saturating_add(n),
                            base[1].saturating_add(n),
                            base[2].saturating_add(n),
                            255,
                        ]
                    })
                    .collect()
            })
            .collect();
        Self { size, layers }
    }

    /// 校验边长非零、层数非空且每层字节长度完全匹配 `size * size * 4`。
    pub fn is_valid(&self) -> bool {
        let expected = (self.size as usize)
            .checked_mul(self.size as usize)
            .and_then(|n| n.checked_mul(4));
        let Some(expected) = expected.filter(|&n| n > 0) else {
            return false;
        };
        !self.layers.is_empty() && self.layers.iter().all(|l| l.len() == expected)
    }

    /// 返回纹理层数量。
    pub fn layer_count(&self) -> usize {
        self.layers.len()
    }

    /// 返回基础层（mip 0）的总字节数。
    pub fn base_bytes(&self) -> usize {
        self.layers.iter().map(Vec::len).sum()
    }
}

/// 2×2 盒式降采样生成下一级 mipmap。
pub fn downsample_2x2(src: &[u8], size: u32) -> Vec<u8> {
    let half = (size / 2).max(1);
    let row = size as usize * 4;
    let last = size.saturating_sub(1) as usize;
    let mut out = Vec::with_capacity((half * half * 4) as usize);
    for y in 0..half as usize {
        let top = &src[(2 * y).min(last) * row..][..row];
        let bottom = &src[(2 * y + 1).min(last) * row..][..row];
        for x in 0..half as usize {
            let (a, b) = ((2 * x).min(last) * 4, (2 * x + 1).min(last) * 4);
            for c in 0..4 {
                let sum = u32::from(top[a + c])
                    + u32::from(top[b + c])
                    + u32::from(bottom[a + c])
                    + u32::from(bottom[b + c]);
                out.push(((sum + 2) / 4) as u8);
            }
        }
    }
    out
}

/// 计算单张方形 RGBA8 图层的完整 mipmap 链（`level 0` 到 `1×1`）。
pub fn build_mip_chain(pixels: &[u8], size: u32) -> Vec<(u32, Vec<u8>)> {
    let mut levels = vec![(size, pixels.to_vec())];
    let mut side = size;
    while side > 1 {
        let next = downsample_2x2(&levels[levels.len() - 1].1, side);
        side = (side / 2).max(1);
        levels.push((side, next));
    }
    levels
}

#[cfg(target_os = "macos")]
mod gpu {
    use std::ptr::NonNull;

    use objc2::rc::Retained;
    use objc2::runtime::ProtocolObject;
    use objc2_metal::{
        MTLDevice, MTLOrigin, MTLPixelFormat, MTLRegion, MTLSamplerAddressMode,
        MTLSamplerDescriptor, MTLSamplerMinMagFilter, MTLSamplerMipFilter, MTLSamplerState,
        MTLSize, MTLStorageMode, MTLTexture, MTLTextureDescriptor, MTLTextureType, MTLTextureUsage,
    };

    use super::{build_mip_chain, TileSet};

    /// Metal 2D 纹理数组单个资源最大允许层数（与苹果 GPU 上限一致）。
    const MAX_ARRAY_LAYERS: usize = 2048;
    /// 最多绑定的纹理数组页数（4 × 2048 = 8192 层，覆盖完整资源包）。
    pub(crate) const TILE_PAGES: usize = 4;

    /// 原生 Metal 分页方块纹理数组与采样器。
    pub(crate) struct TileArray {
        pub(crate) pages: Vec<Retained<ProtocolObject<dyn MTLTexture>>>,
        pub(crate) sampler: Retained<ProtocolObject<dyn MTLSamplerState>>,
        pub(crate) layer_count: usize,
    }

    impl TileArray {
        /// 上传 CPU 侧 [`TileSet`] 到多页 `MTLTextureType::Type2DArray` 并构建 mipmap。
        pub(crate) fn upload(
            device: &ProtocolObject<dyn MTLDevice>,
            set: &TileSet,
        ) -> Result<Self, String> {
            if !set.is_valid() {
                return Err("TileSet 无效：边长须大于 0，层数非空且每层字节长度一致".into());
            }
            let max_total = MAX_ARRAY_LAYERS * TILE_PAGES;
            if set.layers.len() > max_total {
                return Err(format!(
                    "TileSet 层数 {} 超过 Metal 分页上限 {max_total}",
                    set.layers.len()
                ));
            }
            let mip_levels = (set.size.ilog2() + 1) as usize;
            let mut pages = Vec::with_capacity(set.layers.len().div_ceil(MAX_ARRAY_LAYERS));
            for chunk in set.layers.chunks(MAX_ARRAY_LAYERS) {
                pages.push(upload_page(device, set.size, mip_levels, chunk)?);
            }
            let sampler = make_tile_sampler(device)?;
            Ok(Self {
                pages,
                sampler,
                layer_count: set.layers.len(),
            })
        }

        /// 返回指定页纹理；超出已上传页数时回退到第 0 页以保持绑定合法。
        pub(crate) fn page(&self, index: usize) -> &ProtocolObject<dyn MTLTexture> {
            self.pages.get(index).unwrap_or(&self.pages[0]).as_ref()
        }

        /// 创建默认 1×1 白色单层纹理数组，确保未上传资源包前着色器始终有合法绑定。
        pub(crate) fn fallback_white(
            device: &ProtocolObject<dyn MTLDevice>,
        ) -> Result<Self, String> {
            let set = TileSet::new(1, vec![vec![255, 255, 255, 255]]);
            Self::upload(device, &set)
        }
    }

    fn upload_page(
        device: &ProtocolObject<dyn MTLDevice>,
        size: u32,
        mip_levels: usize,
        layers: &[Vec<u8>],
    ) -> Result<Retained<ProtocolObject<dyn MTLTexture>>, String> {
        let desc = MTLTextureDescriptor::new();
        desc.setTextureType(MTLTextureType::Type2DArray);
        desc.setPixelFormat(MTLPixelFormat::RGBA8Unorm);
        // SAFETY: 已校验 size > 0、1 <= layers.len() <= 2048、mip_levels >= 1。
        unsafe {
            desc.setWidth(size as usize);
            desc.setHeight(size as usize);
            desc.setArrayLength(layers.len());
            desc.setMipmapLevelCount(mip_levels);
        }
        desc.setStorageMode(MTLStorageMode::Shared);
        desc.setUsage(MTLTextureUsage::ShaderRead);
        let texture = device
            .newTextureWithDescriptor(&desc)
            .ok_or_else(|| "创建 TileSet 2DArray MTLTexture 失败".to_string())?;
        for (layer_idx, pixels) in layers.iter().enumerate() {
            let chain = build_mip_chain(pixels, size);
            for (level_idx, (side, data)) in chain.iter().enumerate() {
                let row_bytes = (*side as usize) * 4;
                let region = MTLRegion {
                    origin: MTLOrigin { x: 0, y: 0, z: 0 },
                    size: MTLSize {
                        width: *side as usize,
                        height: *side as usize,
                        depth: 1,
                    },
                };
                // SAFETY: `data` 长度精确等于 `side * side * 4`，切片与 mip 级均在有效范围内。
                unsafe {
                    texture.replaceRegion_mipmapLevel_slice_withBytes_bytesPerRow_bytesPerImage(
                        region,
                        level_idx,
                        layer_idx,
                        NonNull::new_unchecked(data.as_ptr() as *mut std::ffi::c_void),
                        row_bytes,
                        data.len(),
                    );
                }
            }
        }
        Ok(texture)
    }

    fn make_tile_sampler(
        device: &ProtocolObject<dyn MTLDevice>,
    ) -> Result<Retained<ProtocolObject<dyn MTLSamplerState>>, String> {
        let desc = MTLSamplerDescriptor::new();
        desc.setMinFilter(MTLSamplerMinMagFilter::Nearest);
        desc.setMagFilter(MTLSamplerMinMagFilter::Nearest);
        desc.setMipFilter(MTLSamplerMipFilter::Linear);
        desc.setSAddressMode(MTLSamplerAddressMode::Repeat);
        desc.setTAddressMode(MTLSamplerAddressMode::Repeat);
        device
            .newSamplerStateWithDescriptor(&desc)
            .ok_or_else(|| "创建方块纹理采样器失败".to_string())
    }
}

#[cfg(target_os = "macos")]
pub(crate) use self::gpu::{TileArray, TILE_PAGES};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placeholder_and_validation_checks() {
        let set = TileSet::placeholder(4);
        assert!(set.is_valid());
        assert_eq!(set.layer_count(), 4);
        assert_eq!(set.base_bytes(), 4 * 16 * 16 * 4);

        assert!(!TileSet::new(0, vec![vec![]]).is_valid());
        assert!(!TileSet::new(4, vec![]).is_valid());
        assert!(!TileSet::new(2, vec![vec![0; 15]]).is_valid());
    }

    #[test]
    fn downsample_and_mip_chain_work() {
        let src: Vec<u8> = [
            [0u8, 0, 0, 255],
            [100, 100, 100, 255],
            [200, 200, 200, 255],
            [100, 100, 100, 255],
        ]
        .concat();
        assert_eq!(downsample_2x2(&src, 2), vec![100, 100, 100, 255]);

        let chain = build_mip_chain(&[255u8; 4 * 4 * 4], 4);
        let sizes: Vec<u32> = chain.iter().map(|(s, _)| *s).collect();
        assert_eq!(sizes, vec![4, 2, 1]);
    }
}
