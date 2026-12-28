//! 把叠好的资源包铺成贴图槽位：每个槽位一张颜色图和它的材质。
mod joins;

use super::compose::{missing, Image};

use super::pack_load::PackStack;
use super::surface::{Surface, FINE_ART};
use super::textures::TileSet;
use mw_scene::voxel::finishes::{COVER_PREFIX, HIGH_PREFIX, SHEET_PREFIXES};
use mw_scene::voxel::glow::{Glow, Soaks};
use mw_scene::voxel::resource::FaceLook;
use std::collections::HashMap;

/// 一个槽位画什么。
#[derive(Clone, Copy)]
enum Slot<'a> {
    /// 某个方块的某一面。
    Face(&'a str, usize),
    /// 直接按名字取的贴图。
    Named(&'a str),
}

/// Leaf clumps, ground cover and tall plants cover this many blocks along each side.
const SHEET_BLOCKS: u32 = 2;
/// Light through a blade of grass, the same as other plants.
const GRASS: Glow = Glow {
    translucency: 0.5,
    emission: 0.,
    soaks: Soaks::Turf,
    inside: None,
};

impl PackStack {
    /// One layer per texture slot used by `blocks` (name and six face slots).
    /// Unclaimed slots and failures get the error checker; each problem is
    /// returned once as a message for the log. Tints sample `climate`
    /// (temperature, humidity), a single point until biome data reaches meshes.
    pub fn build_tiles(
        &self,
        blocks: &[(String, [u16; 6])],
        climate: (f32, f32),
    ) -> (TileSet, Vec<String>) {
        self.build_tiles_named(blocks, &[], climate)
    }

    /// Like [`Self::build_tiles`], plus slots that name a pack texture directly
    /// (slot, texture name). Multi-box models use these: each box face names
    /// its own texture and takes no tint.
    pub fn build_tiles_named(
        &self,
        blocks: &[(String, [u16; 6])],
        named: &[(u16, String)],
        climate: (f32, f32),
    ) -> (TileSet, Vec<String>) {
        let size = self.tile_size();
        let count = blocks
            .iter()
            .flat_map(|b| b.1)
            .chain(named.iter().map(|n| n.0))
            .max()
            .map_or(1, |m| m as usize + 1);
        // 每个槽位归第一个认领它的方块面或贴图名，之后各槽分头画。
        let mut claimed = vec![false; count];
        let mut claim = |slot: u16| !std::mem::replace(&mut claimed[usize::from(slot)], true);
        let mut jobs = Vec::new();
        for (name, slots) in blocks {
            for (face, &slot) in slots.iter().enumerate() {
                if claim(slot) {
                    jobs.push((slot, Slot::Face(name, face)));
                }
            }
        }
        for (slot, name) in named {
            if claim(*slot) {
                jobs.push((*slot, Slot::Named(name)));
            }
        }
        let glows = self.model_glows();
        let drawn = super::par::map(&jobs, |&(_, job)| {
            let mut log = vec![];
            let made = match job {
                Slot::Face(name, face) => self.face_slot(name, face, size, climate, &mut log),
                Slot::Named(name) => self.named_slot(name, &glows, size, climate, &mut log),
            };
            (made, log)
        });
        let mut layers: Vec<Option<(Image, Surface)>> = vec![None; count];
        let mut log = vec![];
        for (&(slot, _), (made, said)) in jobs.iter().zip(drawn) {
            layers[usize::from(slot)] = Some(made);
            log.extend(said);
        }
        log.sort();
        log.dedup();
        let (layers, surfaces) = layers
            .into_iter()
            .map(|l| l.unwrap_or_else(|| (missing(size), Surface::default())))
            .map(|(image, surface)| (image.px, surface))
            .unzip();
        let set = TileSet {
            size,
            layers,
            surfaces,
        };
        (set, log)
    }

    fn face_slot(
        &self,
        name: &str,
        face: usize,
        size: u32,
        climate: (f32, f32),
        log: &mut Vec<String>,
    ) -> (Image, Surface) {
        let look = self.block(name);
        let mut image = self.layer(name, face, size, climate, log);
        let mut surface = look
            .and_then(|b| Some(self.surface_of(&b.face(face)?, size, 1, b.glow)))
            .unwrap_or_default();
        if look.is_some_and(|b| b.joins.is_some()) {
            joins::open_frame(&mut image.px, &mut surface, size, 0);
        }
        (image, surface)
    }

    fn named_slot(
        &self,
        name: &str,
        glows: &HashMap<&str, Glow>,
        size: u32,
        climate: (f32, f32),
        log: &mut Vec<String>,
    ) -> (Image, Surface) {
        if let Some((open, block)) = joins::parse(name) {
            if let Some((look, glow)) = self.block(block).and_then(|b| Some((b.face(0)?, b.glow))) {
                let mut image = self.look_layer(block, &look, size, climate, log);
                let mut surface = self.surface_of(&look, size, 1, glow);
                joins::open_frame(&mut image.px, &mut surface, size, open);
                return (image, surface);
            }
        }
        let sheet = SHEET_PREFIXES.into_iter().find_map(|p| {
            let block = name.strip_prefix(p)?;
            let b = self.block(block)?;
            // Grass on the ground is a plant, whatever the ground below it lets through.
            let grass = p == COVER_PREFIX || p == HIGH_PREFIX;
            Some((block, b.sheet(p)?, if grass { GRASS } else { b.glow }))
        });
        if let Some((block, look, glow)) = sheet {
            let image = self.look_layer(block, look, size, climate, log);
            let surface = self.surface_of(look, size, SHEET_BLOCKS, glow);
            return (image, surface);
        }
        if name.starts_with(PAINTED) {
            let found = self.texture(name).map(|i| i.first_frame());
            let found = found.filter(|i| i.width == i.height && i.width.is_power_of_two());
            if let Some(image) = found {
                let most = size * PAINTED_WIDE;
                let image = match image.width > most {
                    true => image.resized(most),
                    false => image,
                };
                let surface = Surface {
                    atlas: true,
                    ..Surface::default()
                };
                return (image, surface);
            }
        }
        let found = self.texture(name).map(|i| i.first_frame().resized(size));
        if found.is_none() {
            log.push(format!("找不到贴图 {name}"));
        }
        let glow = glows.get(name).copied().unwrap_or_default();
        let look = FaceLook {
            texture: name.to_owned(),
            overlay: None,
            tint: None,
            overlay_tint: None,
        };
        let surface = self.surface_of(&look, size, 1, glow);
        (found.unwrap_or_else(|| missing(size)), surface)
    }

    /// Model textures are shared between blocks, so each takes the strongest numbers of its users.
    /// Only a block's own face textures soak: the wooden frame of a bed must not dry out every plank.
    fn model_glows(&self) -> HashMap<&str, Glow> {
        let mut out: HashMap<&str, Glow> = HashMap::new();
        for look in self.looks() {
            for name in &look.model_textures {
                let own = |f| look.face(f).is_some_and(|l| l.texture == *name);
                let soaks = if (0..6).any(own) {
                    look.glow.soaks
                } else {
                    Soaks::No
                };
                let glow = out.entry(name).or_default();
                *glow = glow.max(Glow { soaks, ..look.glow });
            }
            // 花瓣和花是同一种薄片，一样透光。
            if let Some(petals) = &look.petals {
                let glow = out.entry(&petals.texture).or_default();
                *glow = glow.max(Glow {
                    soaks: Soaks::No,
                    ..look.glow
                });
            }
        }
        out
    }

    /// The surface of one look, `blocks` wide. Where the overlay is solid its own map replaces the one below;
    /// a layer without a map counts as rough and flat.
    fn surface_of(&self, look: &FaceLook, size: u32, blocks: u32, glow: Glow) -> Surface {
        let map = |name: &str| self.surface(name).map(|m| m.first_frame().resized(size));
        let base = map(&look.texture);
        let over = look.overlay.as_deref();
        let over = over.and_then(|n| Some((self.texture(n)?.first_frame().resized(size), map(n))));
        let merged = match over {
            Some((cover, top)) if base.is_some() || top.is_some() => {
                let plain = || Image {
                    width: size,
                    height: size,
                    px: PLAIN.repeat((size * size) as usize),
                };
                let mut out = base.unwrap_or_else(plain);
                let top = top.unwrap_or_else(plain);
                let covered = cover.px.chunks_exact(4).map(|p| p[3] >= 128);
                for ((to, from), covered) in out
                    .px
                    .chunks_exact_mut(4)
                    .zip(top.px.chunks_exact(4))
                    .zip(covered)
                {
                    if covered {
                        to.copy_from_slice(from);
                    }
                }
                Some(out)
            }
            _ => base,
        };
        let drawn = self.texture(&look.texture).map_or(size, |t| t.width);
        let mut surface = Surface::new(merged.map(|m| m.px), size / drawn.max(1), blocks, glow);
        surface.fine = !surface.map.is_empty() && drawn >= FINE_ART * blocks;
        surface
    }
}

/// 手画机器的整张贴图用这个前缀起名（`tools/rig_skin.py`），不缩放到一层大小，进图集。
const PAINTED: &str = "rig_art_";
/// 图集一块最多是一层的几倍宽。
const PAINTED_WIDE: u32 = 4;

/// A texel of a layer that has no map of its own: rough, not metal, dark, at the surface.
const PLAIN: [u8; 4] = [26, 0, 0, 255];
