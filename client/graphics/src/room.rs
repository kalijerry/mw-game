//! 换到高档或最高档之前先看显存够不够：按窗口尺寸试着占一次再还掉。
//! 它们的贴图有一大半到画的时候才建，那时才发现不够，程序只能退出。
use crate::voxel::surface_array::guarded;
use crate::Renderer;
use wgpu::*;

/// 最高档连同时域抗锯齿和景深，每个窗口像素要占多少字节，`tests/room.rs` 按实际用量核对；
/// 另加全局光照的 4 字节。
const PER_PIXEL: u64 = 136;
/// 不随窗口变的部分：阴影图、灯影图、阳光染色图、云、环境贴图和倒影用的体素网格，
/// 加全局光照的探针 42 MiB（`mw-radiance` 的 `buffers.rs`）。关掉它也按这么多算，免得打开时才发现不够。
/// 爆炸的烟火场 42 MB（`mw-blastfx` 的 `volumes.rs`），第一次爆炸才占，同样先算进来。
const FIXED: u64 = 246 << 20;
/// 试占时每像素 16 字节的贴图格式。
const TRIAL: TextureFormat = TextureFormat::Rgba32Float;

/// 窗口为 `size` 时最高档要占的显存，字节，含余量。
pub fn top_bytes([w, h]: [u32; 2]) -> u64 {
    u64::from(w) * u64::from(h) * PER_PIXEL + FIXED
}

impl Renderer {
    /// 窗口尺寸不变时，显卡还能不能再分出最高档要的显存。高档只少几个百分点，也按它算。占不到时返回原因。
    ///
    /// 有的驱动会把装不下的部分悄悄挪到内存里，那种情况查不出来，只会变慢。
    pub fn room_for_layered(&self) -> Result<(), String> {
        let size = self.screen.size.map(|v| v.max(1));
        trial(&self.screen.device, size, top_bytes(size))
    }

    /// 已经按 `held` 个窗口像素占着显存时，长到现在的窗口还放不放得下。只试多出来的部分。
    pub fn room_to_grow(&self, held: u64) -> Result<(), String> {
        let more = self.window_pixels().saturating_sub(held) * PER_PIXEL;
        trial(
            &self.screen.device,
            self.screen.size.map(|v| v.max(1)),
            more,
        )
    }

    /// 窗口有多少像素。
    pub fn window_pixels(&self) -> u64 {
        self.screen.size.map(u64::from).iter().product()
    }
}

/// 方块贴图放得下时还要给别的东西留的显存。
const SPARE: u64 = 1 << 30;

impl Renderer {
    /// 这套方块贴图（边长 `side`、共 `layers` 层）传上去之后，最高档还放不放得下。
    /// 按颜色、材质、细节三份带缩小层级的数组估算。
    pub fn room_for_tiles(&self, side: u32, layers: usize) -> Result<(), String> {
        let size = self.screen.size.map(|v| v.max(1));
        let bytes = tile_bytes(side, layers) + top_bytes(size) + SPARE;
        trial(&self.screen.device, size, bytes)
    }
}

/// 方块贴图三份数组占的显存，字节。
pub fn tile_bytes(side: u32, layers: usize) -> u64 {
    u64::from(side) * u64::from(side) * 4 * 4 / 3 * 3 * layers as u64
}

/// 用尺寸为 `size` 的贴图凑满 `bytes` 字节，再全部还掉。
fn trial(device: &Device, size: [u32; 2], bytes: u64) -> Result<(), String> {
    let [width, height] = size;
    let each = u64::from(width) * u64::from(height) * 16;
    guarded(device, || {
        let taken: Vec<_> = (0..bytes.div_ceil(each))
            .map(|_| {
                device.create_texture(&TextureDescriptor {
                    label: Some("room trial"),
                    size: Extent3d {
                        width,
                        height,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: TextureDimension::D2,
                    format: TRIAL,
                    usage: TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                })
            })
            .collect();
        taken.iter().for_each(Texture::destroy);
    })
}
