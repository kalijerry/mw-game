//! 高空地表的常驻槽位与四叉树索引。整表替换，像素只上传新到的瓦片。
use wgpu::*;

// 预留一圈相邻取样，线性过滤时能跨越瓦片边界。2040² 可放入最小 2048² 贴图。
const SIDE: u32 = 34;
const ACROSS: u32 = 60;
const SLOTS: usize = 3584;
const ROOT: i64 = 32 << 20;

/// 一次高空更新。每个世界独占一套槽位，不得跳过中间更新中的像素。
pub struct Aerial {
    /// 西北角世界坐标。前 16 项为四行四列的根，每根边长为 32 × 2²⁰ 格。
    pub origin: [i64; 2],
    /// 低 16 位为槽号加一，0 缺页。高 16 位为首个子节点下标，0 为叶。
    /// 四子连续，依次为西北、东北、西南、东南。空表撤下高空。
    pub links: Vec<u32>,
    /// 槽号（0..3584）与 34×34 取样，内层 32×32 列中心，边缘外扩一列。
    /// 颜色为显示编码，末通道为离海高度，0 是水面。
    pub tiles: Vec<(u32, Vec<[u8; 4]>)>,
}

pub(crate) struct Pages {
    image: Texture,
    pub view: TextureView,
    pub links: Buffer,
    center: Option<[i64; 2]>,
}

fn texture(device: &Device, side: u32) -> Texture {
    device.create_texture(&TextureDescriptor {
        label: Some("high altitude terrain"),
        size: Extent3d {
            width: side,
            height: side,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format: TextureFormat::Rgba8Unorm,
        usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

impl Pages {
    pub fn new(device: &Device) -> Self {
        // 普通相机只需要占位图。四个节点打包成一组，页表小于 16 KiB。
        let image = texture(device, 1);
        Self {
            view: image.create_view(&TextureViewDescriptor::default()),
            image,
            links: device.create_buffer(&BufferDescriptor {
                label: Some("high altitude pages"),
                size: (SLOTS * 4) as u64,
                usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            center: None,
        }
    }

    pub fn set(&mut self, device: &Device, queue: &Queue, data: Aerial) {
        self.center = None;
        let n = data.links.len();
        if !(16..=SLOTS).contains(&n) {
            return;
        }
        if self.image.width() == 1 {
            self.image = texture(device, ACROSS * SIDE);
            self.view = self.image.create_view(&TextureViewDescriptor::default());
        }
        for (slot, tile) in data.tiles {
            if slot as usize >= SLOTS || tile.len() != (SIDE * SIDE) as usize {
                return;
            }
            queue.write_texture(
                TexelCopyTextureInfo {
                    texture: &self.image,
                    mip_level: 0,
                    origin: Origin3d {
                        x: slot % ACROSS * SIDE,
                        y: slot / ACROSS * SIDE,
                        z: 0,
                    },
                    aspect: TextureAspect::All,
                },
                bytemuck::cast_slice(&tile),
                TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(SIDE * 4),
                    rows_per_image: None,
                },
                Extent3d {
                    width: SIDE,
                    height: SIDE,
                    depth_or_array_layers: 1,
                },
            );
        }
        let mut links = [0u32; SLOTS];
        links[..n].copy_from_slice(&data.links);
        queue.write_buffer(&self.links, 0, bytemuck::cast_slice(&links));
        self.center = Some(data.origin.map(|v| v.saturating_add(2 * ROOT)));
    }

    pub fn uniform(&self, origin: [i64; 2], sea: f32, eye_y: f32) -> [f32; 4] {
        let Some([x, z]) = self.center else {
            return [0.; 4];
        };
        // 中心与渲染原点都对齐到 4096，先在整数域相减，射线始终在局部空间求交。
        let x = x.saturating_sub(origin[0]);
        let z = z.saturating_sub(origin[1]);
        if x.abs_diff(0).max(z.abs_diff(0)) > ROOT as u64 || eye_y <= sea + 4096. {
            return [0.; 4];
        }
        [x as f32, z as f32, sea, 1.]
    }
}
