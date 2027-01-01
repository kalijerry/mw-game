//! 玻璃本体与日光染色共用一张只读表。按顶点使用的分页层号直接寻址。
use crate::voxel::layers::{pages, PAGE};
use crate::voxel::surface::Surface;
use mw_scene::voxel::glow::Inside;
use wgpu::util::{BufferInitDescriptor, DeviceExt};
use wgpu::{Buffer, BufferUsages, Device};

/// 吸收与散射均非负。负散射专指薄片，和全白、全透明的玻璃分开。
const PANE: [f32; 4] = [0., 0., 0., -1.];
const LEAST_LEFT: f32 = 0.002;

/// 一格厚的 `inside` 换成每格的吸收和散射系数。
fn coefficients(inside: Inside) -> [f32; 4] {
    let lost = |left: f32| -left.max(LEAST_LEFT).ln();
    // 颜色按显示空间写，和贴图一样换成线性。
    let [r, g, b] = inside.tint.map(|c| lost((f32::from(c) / 255.).powf(2.2)));
    [r, g, b, lost(1. - f32::from(inside.cloudy) / 255.)]
}

/// 首行是液体层号。只写到最后一个有介质的层，页间空位和普通薄片相同。
fn rows(layers: &[(Surface, Vec<u8>)], per_page: usize) -> Vec<[f32; 4]> {
    let mut rows = vec![[0.; 4], PANE];
    for (page, group) in pages(layers, per_page).into_iter().enumerate() {
        for (i, (surface, _)) in group.iter().enumerate() {
            if let Some(inside) = surface.inside {
                let at = 1 + page * PAGE + i;
                rows.resize(at + 1, PANE);
                rows[at] = coefficients(inside);
            }
        }
    }
    rows
}

pub fn upload(device: &Device, layers: &[(Surface, Vec<u8>)], per_page: usize) -> Buffer {
    let data = rows(layers, per_page);
    device.create_buffer_init(&BufferInitDescriptor {
        label: Some("transparent media by tile"),
        contents: bytemuck::cast_slice(&data),
        usage: BufferUsages::STORAGE | BufferUsages::COPY_DST,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voxel::layers::{ATLAS, PAGES};

    fn layer(tint: [u8; 3], cloudy: u8) -> (Surface, Vec<u8>) {
        let inside = Some(Inside { tint, cloudy });
        (
            Surface {
                inside,
                ..Default::default()
            },
            Vec::new(),
        )
    }

    #[test]
    fn panes_and_glass_stay_distinct_across_short_pages() {
        let mut layers = vec![
            layer([255; 3], 0),
            Default::default(),
            layer([40, 64, 255], 1),
            layer([255; 3], 0),
            layer([10, 255, 80], 0),
            Default::default(),
        ];
        let data = rows(&layers, 2);
        assert_eq!(data[1], [0.; 4]);
        assert!(data[2..=PAGE].iter().all(|x| *x == PANE));
        assert!(data[PAGE + 1][3] > 0.);
        assert_eq!(data[PAGE + 2], data[1]);
        assert_eq!(data.len(), 2 * PAGE + 2);
        layers.reverse();
        let reversed = rows(&layers, 2);
        assert_eq!(reversed[2], data[2 * PAGE + 1]);
        assert_eq!(reversed[PAGE + 2], data[PAGE + 1]);
        assert_eq!(reversed[2 * PAGE + 2], data[1]);
        assert_eq!(rows(&[], 2).len(), 2);
    }

    #[test]
    fn distinct_media_fit_every_resident_layer() {
        let layers: Vec<_> = (0..ATLAS)
            .map(|i| {
                layer(
                    [(i / 128 + 16) as u8, (i % 128 + 32) as u8, 255],
                    (i % 2) as u8,
                )
            })
            .collect();
        let data = rows(&layers, PAGE);
        assert_eq!(data.len(), PAGES * PAGE + 1);
        for (i, m) in data[1..].iter().enumerate() {
            let r = (i / 128 + 16) as f32 / 255.;
            let g = (i % 128 + 32) as f32 / 255.;
            assert!((m[0] + 2.2 * r.ln()).abs() < 1e-5);
            assert!((m[1] + 2.2 * g.ln()).abs() < 1e-5);
            assert_eq!(m[2], 0.);
            assert_eq!(m[3] > 0., i % 2 == 1);
        }
    }
}
