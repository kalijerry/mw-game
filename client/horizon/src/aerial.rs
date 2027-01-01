//! 高空地表的常驻槽位与四叉树索引。整表替换，像素只上传新到的瓦片。
use wgpu::*;

// 预留一圈相邻取样，线性过滤时能跨越瓦片边界。2040² 可放入最小 2048² 贴图。
const SIDE: u32 = 34;
const ACROSS: u32 = 60;
const SLOTS: usize = 3584;
const ROOT: i64 = 32 << 20;
const MISSING: usize = u16::MAX as usize;

/// 一次高空更新。每个世界独占一套槽位，不得跳过中间更新中的像素。
pub struct Aerial {
    /// 西北角世界坐标。前 16 项为四行四列的根，每根边长为 32 × 2²⁰ 格。
    pub origin: [i64; 2],
    /// 低 16 位为槽号加一，0 缺页。高 16 位为首个子节点下标，0 为叶。
    /// 四子连续，依次为西北、东北、西南、东南。空表撤下高空。
    pub links: Vec<u32>,
    /// 槽号（0..3584）与 34×34 取样，内层 32×32 列中心，边缘外扩一列。
    /// 颜色为显示编码。末通道为离海高度，超过 64 格后压缩，0 表示海面。
    pub tiles: Vec<(u32, Vec<[u8; 4]>)>,
}

pub(crate) struct Pages {
    image: Texture,
    pub view: TextureView,
    pub links: Buffer,
    center: Option<[i64; 2]>,
}

// 每个槽和首子下标都放得下 12 位。空出的 8 位标出同级缺页的四边与四角，
// 只沿这些边渐退到父页，避免整齐的瓦片接缝。邻居按父子关系推算一次，
// 比在每个像素里对四边重复走树少很多查表。
fn page_table(links: &[u32]) -> [u32; SLOTS] {
    let mut table = [0; SLOTS];
    let mut near = [[MISSING as u16; 4]; SLOTS];
    let present = |i| {
        links
            .get(i)
            .is_some_and(|&v| (1..=SLOTS as u32).contains(&(v & 65535)))
    };
    let children = |i| {
        if !present(i) {
            return None;
        }
        let first = (links[i] >> 16) as usize;
        (first > i && first + 4 <= links.len()).then_some(first)
    };
    for (i, neighbors) in near[..16].iter_mut().enumerate() {
        for (d, other) in neighbors.iter_mut().enumerate() {
            // 西、东、北、南。根外不接到下一行。
            let stride = if d < 2 { 1 } else { 4 };
            let at = i / stride % 4;
            let back = d & 1 == 0;
            if (back && at != 0) || (!back && at != 3) {
                *other = if back { i - stride } else { i + stride } as u16;
            }
        }
    }
    for i in 0..links.len() {
        let Some(first) = children(i) else { continue };
        for q in 0..4 {
            for (d, n) in near[i].into_iter().enumerate() {
                let axis = d / 2;
                let across = (q >> axis) & 1 == d % 2;
                let base = if across {
                    children(n as usize)
                } else {
                    Some(first)
                };
                if let Some(at) = base {
                    near[first + q][d] = (at + (q ^ (1 << axis))) as u16;
                }
            }
        }
    }
    for (i, &link) in links.iter().enumerate() {
        if !present(i) {
            continue;
        }
        let mut entry = (link & 65535) | (children(i).unwrap_or(0) as u32) << 16;
        for (d, n) in near[i].into_iter().enumerate() {
            if !present(n as usize) {
                entry |= 1 << (12 + d);
            }
            let row = near[i][2 + d / 2] as usize;
            if row == MISSING || !present(near[row][d % 2] as usize) {
                entry |= 1 << (28 + d);
            }
        }
        table[i] = entry;
    }
    table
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
        if n == 0 && self.image.width() != 1 {
            self.image = texture(device, 1);
            self.view = self.image.create_view(&TextureViewDescriptor::default());
        }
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
        let links = page_table(&data.links);
        queue.write_buffer(&self.links, 0, bytemuck::cast_slice(&links));
        self.center = Some(data.origin.map(|v| v.saturating_add(2 * ROOT)));
    }

    pub fn uniform(&self, origin: [i64; 2], sea: f32, eye_y: f32) -> [f32; 4] {
        let Some([x, z]) = self.center else {
            return [0., 0., sea, 0.];
        };
        // 中心与渲染原点都对齐到 4096，先在整数域相减，射线始终在局部空间求交。
        let x = x.saturating_sub(origin[0]);
        let z = z.saturating_sub(origin[1]);
        if x.abs_diff(0).max(z.abs_diff(0)) > ROOT as u64 || eye_y <= sea + 4096. {
            return [0., 0., sea, 0.];
        }
        [x as f32, z as f32, sea, 1.]
    }
}
