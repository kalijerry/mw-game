//! 标题页独立的正交小视口。逐三角形插值深度和贴图坐标，叠穿时按像素遮挡。
//! 只处理原点上的样板人；两种桌面后端都只需画一张普通界面贴图。
use egui::{Color32, ColorImage};
use glam::{Quat, Vec2, Vec3};
use mw_graphics::voxel::compose::Image;
use mw_scene::voxel::vertex::{flags, FINE_UV_STEPS};
use mw_scene::voxel::{ChunkMesh, ChunkVertex};

const WIDTH: usize = 320;
const HEIGHT: usize = 400;

/// 仅对当前帧的样板人有效。坐标相对预览贴图，和界面缩放无关。
#[derive(Default)]
pub(super) struct Selection {
    pub click: Option<egui::Pos2>,
    pub bounds: Option<egui::Rect>,
}

struct Canvas {
    image: ColorImage,
    depth: Vec<f32>,
    turn: Quat,
    center: Vec3,
    zoom: f32,
}

pub(super) fn draw(
    meshes: &[ChunkMesh],
    tiles: &[Option<Image>],
    yaw: f32,
    zoom: f32,
    rise: f32,
    selection: Option<(&mut Selection, &mut usize, usize)>,
) -> ColorImage {
    let mut canvas = Canvas {
        image: ColorImage::filled([WIDTH, HEIGHT], Color32::TRANSPARENT),
        depth: vec![f32::INFINITY; WIDTH * HEIGHT],
        // 镜头跟随一半的起跳高度。默认倍率下看得出腾空，也能看全头饰。
        center: Vec3::Y * (1.08 + rise * 0.5),
        turn: Quat::from_rotation_x(0.08) * Quat::from_rotation_y(yaw),
        zoom: HEIGHT as f32 * 0.4 * zoom,
    };
    // 样板人无持物和装备，衣橱盒子排在最后，每盒六面各两个三角形。
    // 只在点选的那帧跟踪一个像素的深度变化，沿用可见性和透明裁剪。
    const BOX: usize = 36;
    let mut hit = None;
    let mut z = f32::INFINITY;
    let pixel = selection.as_ref().and_then(|(s, _, _)| s.click).map(|p| {
        let x = ((p.x * WIDTH as f32) as usize).min(WIDTH - 1);
        let y = ((p.y * HEIGHT as f32) as usize).min(HEIGHT - 1);
        y * WIDTH + x
    });
    for chunk in meshes {
        for part in [&chunk.opaque, &chunk.translucent] {
            for (i, tri) in part.indices.chunks_exact(3).enumerate() {
                let [a, b, c] = [0, 1, 2].map(|i| &part.vertices[tri[i] as usize]);
                let image = tiles.get(a.tile as usize).and_then(Option::as_ref);
                canvas.triangle([a, b, c], image);
                if let Some(k) = pixel {
                    if canvas.depth[k] < z {
                        z = canvas.depth[k];
                        hit = Some(i / 12);
                    }
                }
            }
        }
    }
    if let Some((state, selected, count)) = selection {
        state.click = None;
        state.bounds = None;
        if let [chunk] = meshes {
            let mesh = &chunk.opaque;
            if let Some(first) = (mesh.indices.len() / BOX).checked_sub(count) {
                if let Some(index) = hit
                    .and_then(|i| i.checked_sub(first))
                    .filter(|&i| i < count)
                {
                    *selected = index;
                }
                let start = (first + *selected) * BOX;
                let mut rect = egui::Rect::NOTHING;
                for &i in &mesh.indices[start..start + BOX] {
                    let p = canvas.project(&mesh.vertices[i as usize]);
                    rect.extend_with(egui::pos2(p.x / WIDTH as f32, p.y / HEIGHT as f32));
                }
                state.bounds = Some(rect);
            }
        }
    }
    canvas.image
}

impl Canvas {
    fn project(&self, vertex: &ChunkVertex) -> Vec3 {
        let p = self.turn * (Vec3::from(vertex.pos) - self.center);
        Vec3::new(
            WIDTH as f32 * 0.5 - p.x * self.zoom,
            HEIGHT as f32 * 0.5 - p.y * self.zoom,
            p.z * self.zoom,
        )
    }

    fn triangle(&mut self, vertices: [&ChunkVertex; 3], image: Option<&Image>) {
        let [a, b, c] = vertices.map(|v| self.project(v));
        let normal = (b - a).cross(c - a);
        if normal.z >= -0.0001 {
            return;
        }
        let lo = a.min(b).min(c).floor().max(Vec3::ZERO);
        let hi = a.max(b).max(c).ceil();
        let flags = vertices[0].flags;
        let shade = if flags & flags::EMISSIVE != 0 {
            1.
        } else {
            let light = Vec3::new(0.42, -0.66, -0.62);
            0.61 + 0.45 * normal.normalize().dot(light).max(0.)
        };
        let step = if flags & flags::FINE_UV == 0 {
            1.
        } else {
            FINE_UV_STEPS
        };
        let [uv, u, v] = vertices.map(|p| Vec2::from(p.uv()) / step);
        let ab = b - a;
        let ac = c - a;
        let du = Vec2::new(ac.y, -ac.x) / normal.z;
        let dv = Vec2::new(-ab.y, ab.x) / normal.z;
        for y in lo.y as usize..(hi.y as usize).min(HEIGHT) {
            for x in lo.x as usize..(hi.x as usize).min(WIDTH) {
                let d = Vec2::new(x as f32 + 0.5, y as f32 + 0.5) - a.truncate();
                let (s, t) = (d.dot(du), d.dot(dv));
                if s < 0. || t < 0. || s + t > 1. {
                    continue;
                }
                let i = y * WIDTH + x;
                let z = a.z + s * ab.z + t * ac.z;
                if z >= self.depth[i] {
                    continue;
                }
                let point = uv + s * (u - uv) + t * (v - uv);
                let [r, g, b, alpha] = sample(image, point);
                if alpha < 128 {
                    continue;
                }
                let lit = |c: u8| (f32::from(c) * shade) as u8;
                self.image.pixels[i] = Color32::from_rgb(lit(r), lit(g), lit(b));
                self.depth[i] = z;
            }
        }
    }
}

fn sample(image: Option<&Image>, point: Vec2) -> [u8; 4] {
    let Some(image) = image else {
        return [145, 154, 159, 255];
    };
    let pixel = |u: f32, length: u32| ((u * length as f32) as u32).min(length - 1);
    let col = pixel(point.x, image.width);
    let row = pixel(point.y, image.height);
    let offset = ((row * image.width + col) * 4) as usize;
    std::array::from_fn(|i| image.px[offset + i])
}
