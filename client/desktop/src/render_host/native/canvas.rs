//! 宿主界面和手持物。纹理增量只传脏行，三角形的裁剪矩形以物理像素表示。
use super::{
    abi::Patch,
    pool::{words, Block, Pool},
};
use egui::{epaint::Primitive, TextureId, TexturesDelta};
use glam::Vec3;
use std::{collections::HashMap, ops::Range};

struct Image {
    block: Block,
    width: u32,
    height: u32,
    pixels: Vec<u32>,
    dirty: Range<usize>,
}
impl Image {
    fn allocate(pool: &mut Pool, width: u32, height: u32, pixels: Vec<u32>) -> Self {
        let block = pool.allocate(pixels.len());
        Self {
            block,
            width,
            height,
            dirty: 0..pixels.len(),
            pixels,
        }
    }
    fn patch(&mut self, pos: [usize; 2], src: &egui::ColorImage) {
        let stride = self.width as usize;
        let [w, h] = src.size;
        let [x, y] = pos;
        if w == 0 || h == 0 || x + w > stride || y + h > self.height as usize {
            return;
        }
        let range = (y * stride + x)..((y + h - 1) * stride + x + w);
        if self.dirty.is_empty() {
            self.dirty = range;
        } else {
            self.dirty.start = self.dirty.start.min(range.start);
            self.dirty.end = self.dirty.end.max(range.end);
        }
        for (i, row) in src.pixels.chunks_exact(w).enumerate() {
            let first = (i + y) * stride + x;
            for (a, c) in self.pixels[first..first + w].iter_mut().zip(row) {
                *a = u32::from_le_bytes(c.to_array());
            }
        }
    }
}

#[derive(Default)]
pub(super) struct Canvas {
    pool: Pool,
    pages: HashMap<TextureId, Image>,
    hand_images: Vec<Image>,
    hand_key: Option<u64>,
    deferred: Vec<TextureId>,
    pub hand: Vec<u32>,
    pub ui: Vec<u32>,
    pub indices: u32,
    pub lamp: f32,
}

impl Canvas {
    pub fn update(&mut self, delta: TexturesDelta) {
        for id in self.deferred.drain(..) {
            if let Some(old) = self.pages.remove(&id) {
                self.pool.release(old.block);
            }
        }
        for (id, d) in delta.set {
            let egui::ImageData::Color(src) = d.image;
            if let Some(pos) = d.pos {
                if let Some(old) = self.pages.get_mut(&id) {
                    old.patch(pos, &src);
                }
            } else {
                if let Some(old) = self.pages.remove(&id) {
                    self.pool.release(old.block);
                }
                let pixels = src
                    .pixels
                    .iter()
                    .map(|c| u32::from_le_bytes(c.to_array()))
                    .collect();
                self.pages.insert(
                    id,
                    Image::allocate(
                        &mut self.pool,
                        src.width() as u32,
                        src.height() as u32,
                        pixels,
                    ),
                );
            }
        }
        self.deferred = delta.free;
    }

    pub fn build(
        &mut self,
        ctx: &egui::Context,
        full: egui::FullOutput,
        layout: super::layout::Layout,
        size: [u32; 2],
        output: [u32; 2],
    ) {
        self.update(full.textures_delta);
        if full.shapes.is_empty() {
            self.ui.clear();
            self.indices = 0;
            return;
        }
        let jobs = ctx.tessellate(full.shapes, full.pixels_per_point);
        let scale = full.pixels_per_point;
        let size = egui::vec2(size[0] as f32, size[1] as f32);
        let target = egui::vec2(output[0] as f32, output[1] as f32);
        let factor = target / size.max(egui::Vec2::splat(1.));
        let project = |p: egui::Pos2| (layout.map(p * scale, size).to_vec2() * factor).to_pos2();
        let total = jobs
            .iter()
            .map(|j| match &j.primitive {
                Primitive::Mesh(m) if self.pages.contains_key(&m.texture_id) => m.indices.len(),
                _ => 0,
            })
            .sum::<usize>();
        self.ui.clear();
        self.ui.resize(total, 0);
        self.indices = total as u32;
        let mut cursor = 0;
        for job in jobs {
            let Primitive::Mesh(mesh) = job.primitive else {
                continue;
            };
            let Some(tex) = self.pages.get(&mesh.texture_id) else {
                continue;
            };
            let base = ((self.ui.len() - total) / 12) as u32;
            for i in mesh.indices {
                self.ui[cursor] = base + i;
                cursor += 1;
            }
            let clip = job.clip_rect;
            let (a, b) = (project(clip.min), project(clip.max));
            let rect = [a.x, a.y, b.x, b.y].map(f32::to_bits);
            for v in mesh.vertices {
                let p = project(v.pos);
                self.ui.extend([p.x, p.y, v.uv.x, v.uv.y].map(f32::to_bits));
                self.ui.extend([
                    u32::from_le_bytes(v.color.to_array()),
                    tex.block.start,
                    tex.width,
                    tex.height,
                ]);
                self.ui.extend(rect);
            }
        }
    }

    pub fn update_hand(
        &mut self,
        hand: &mut crate::hand::Hand,
        game: &mw_play::VoxelGame,
        view: crate::hand::View<'_>,
        sun: Vec3,
        day: f32,
    ) {
        self.hand.clear();
        let (lamp, draw) = hand.step_hand(game, view, Some(sun), false);
        self.lamp = (lamp[3] as f32).clamp(0., 1.);
        let Some(step) = draw else {
            return;
        };
        if self.hand_key != Some(step.key) {
            self.hand_key = Some(step.key);
            for old in self.hand_images.drain(..) {
                self.pool.release(old.block);
            }
            for image in step.images {
                self.hand_images.push(Image::allocate(
                    &mut self.pool,
                    image.width,
                    image.height,
                    words(&image.px).collect(),
                ));
            }
        }
        let l = step.light;
        for tri in step.vertices.chunks_exact(3) {
            let Some(tex) = self.hand_images.get(tri[0].image as usize) else {
                continue;
            };
            for v in tri {
                let n = step.view_to_world * Vec3::from(v.normal);
                let light = 0.22
                    + day * l.sky * (0.55 + 0.18 * n.y + 0.25 * l.sun * n.dot(sun).max(0.))
                    + 0.7 * l.block;
                self.hand.extend(v.pos.map(f32::to_bits));
                self.hand.push(light.to_bits());
                self.hand.extend(v.uv.map(f32::to_bits));
                self.hand
                    .extend([tex.block.start, tex.width | (tex.height << 16)]);
            }
        }
    }

    pub fn patches<'a>(&'a self, out: &mut Vec<Patch<'a>>) {
        for t in self.pages.values().chain(&self.hand_images) {
            if !t.dirty.is_empty() {
                out.push(Patch::new(
                    3,
                    t.block.start + t.dirty.start as u32,
                    &t.pixels[t.dirty.clone()],
                ));
            }
        }
    }
    pub fn clear_pending(&mut self) {
        for t in self.pages.values_mut().chain(&mut self.hand_images) {
            t.dirty = 0..0;
        }
    }
    pub fn restore(&mut self) {
        for t in self.pages.values_mut().chain(&mut self.hand_images) {
            t.dirty = 0..t.pixels.len();
        }
    }
}
