//! 从 `draw` 拆出：`paint_vehicles`、`still`、`chunks` 等。

use super::*;

/// 网格没变的一帧。
pub(super) fn still(key: SpaceKey, place: Placement, hidden: bool) -> SpaceFrame {
    SpaceFrame {
        id: SpaceId(key.0),
        place,
        cut: false,
        hidden,
        bend: None,
        meshes: Vec::new(),
        removed: Vec::new(),
    }
}

/// 一个范围盖住的区块。
pub(super) fn chunks((lo, hi): ([i32; 3], [i32; 3])) -> impl Iterator<Item = ChunkPos> {
    let span = |i: usize| lo[i].div_euclid(16)..=hi[i].div_euclid(16);
    let (y, z) = (span(1), span(2));
    span(0).flat_map(move |x| {
        let z = z.clone();
        y.clone().flat_map(move |y| {
            z.clone()
                .map(move |z| ChunkPos::new(coord(x), coord(y), coord(z)))
        })
    })
}

impl SpaceHost {
    pub(super) fn paint_vehicles(&mut self, world: &World, slots: &SlotMap, out: &mut SpaceDraws) {
        let (Some(yard), Some(registry)) = (&self.yard, &self.registry) else {
            return;
        };
        let keys: Vec<SpaceKey> = yard.fleet.keys().collect();
        let mut swaps = SWAPS;
        let mut visible = Vec::new();
        self.painter
            .asleep
            .retain(|k| yard.fleet.pose(*k).is_some());
        for key in keys {
            let (Some(pose), Some(bounds)) = (yard.fleet.shown(key), yard.fleet.bounds(key)) else {
                continue;
            };
            let Some(space) = self.spaces.get_mut(key) else {
                continue;
            };
            let place = placement(&pose);
            let size = Vec3::from(std::array::from_fn(|i| {
                (bounds.1[i] - bounds.0[i] + 1) as f32
            }));
            let far = self.outlook.eye.distance(place.at) as f32 - size.length();
            if !detail::seen(far, size.length(), self.outlook.sight) {
                // 改过的方块留在 `space` 里，看得见时再补。
                self.painter.asleep.insert(key);
                if let Some(drawn) = self.painter.drawn.get_mut(&key) {
                    drawn.place = place;
                    out.frames.push(still(key, place, true));
                }
                continue;
            }
            self.painter.asleep.remove(&key);
            let dirty = space.take_dirty();
            space.take_changes();
            let light = around(world, registry, &pose, bounds);
            let fresh = !self.painter.drawn.contains_key(&key);
            let drawn = self.painter.drawn.entry(key).or_insert_with(|| Drawn {
                chunks: BTreeSet::new(),
                place,
                light,
                level: 0,
                linger: LINGER,
            });
            drawn.place = place;
            let dim = light.sky.abs_diff(drawn.light.sky) >= NOTICE
                || light.block.abs_diff(drawn.light.block) >= NOTICE;
            let mut level = detail::level(far, drawn.level);
            // 一队车同时跨过分界时分几帧换。
            if !fresh && level != drawn.level {
                match swaps {
                    0 => level = drawn.level,
                    _ => swaps -= 1,
                }
            }
            let swapped = std::mem::replace(&mut drawn.level, level) != level;
            let mut frame = still(key, place, false);
            frame.cut = fresh;
            let mut todo: Vec<ChunkPos> = if fresh || dim || swapped {
                drawn.light = light;
                chunks(bounds).chain(drawn.chunks.iter().copied()).collect()
            } else {
                dirty
            };
            let armor = (&yard.fleet, &yard.catalog);
            let ad = &mut self.armor_draw;
            ad.sync_fleet(armor, key, space, registry, place, drawn.light, &mut todo);
            visible.push(key);
            self.restaged.extend(todo.iter().map(|c| (key, *c)));
            let shell = Shell {
                space,
                registry,
                hidden: &yard.hidden,
                light: drawn.light,
                top: bounds.1[1],
            };
            for c in BTreeSet::from_iter(todo) {
                let mesh = if level == 0 {
                    let mut mesh = GreedyMesher.mesh(&shell, &**registry, c);
                    GreedyMesher.decorate(c, &mut mesh);
                    mesh
                } else {
                    LodMesher::new(detail::STEPS[level]).mesh(&shell, &**registry, c)
                };
                let part = |m| mesh_part(m, &**slots, None);
                let (opaque, translucent) = (part(&mesh.opaque), part(&mesh.translucent));
                let at = delta3([c.x, c.y, c.z], [0; 3]);
                if opaque.is_empty() && translucent.is_empty() {
                    if drawn.chunks.remove(&c) {
                        frame.removed.push(at);
                    }
                    continue;
                }
                drawn.chunks.insert(c);
                self.painter.revision += 1;
                let mut cm = ChunkMesh {
                    key: at.map(i64::from),
                    revision: self.painter.revision,
                    opaque,
                    translucent,
                    // 有车轮或桨时 Shell 不提供整块数据。灯要从原空间取，随网格一起更新。
                    lamps: mw_scene::voxel::lamps::lamps_in(shell.space, c, shell.registry),
                };
                if level == 0 {
                    self.armor_draw.deform_chunk(key, c, &mut cm);
                }
                frame.meshes.push(cm);
            }
            out.frames.push(frame);
        }
        self.armor_draw.rebuild_combined(self.outlook.eye, &visible);
        self.painter.drawn.retain(|key, d| {
            if yard.fleet.pose(*key).is_some() {
                return true;
            }
            d.linger = d.linger.saturating_sub(1);
            if d.linger == 0 {
                self.armor_draw.remove_vehicle(*key);
                out.gone.push(SpaceId(key.0));
            } else {
                out.frames.push(still(*key, d.place, false));
            }
            d.linger > 0
        });
    }
}

impl VoxelGame {
    /// 附着空间和巨型建筑这一帧的画面，每帧取一次，交给渲染器。镜头在 `eye`，雾在 `sight` 格处满：
    /// 离得远的换粗网格，融进雾里的不更新。
    pub fn space_draws(&mut self, eye: impl Into<DVec3>, sight: f32) -> SpaceDraws {
        let eye = eye.into();
        self.dim.spaces.outlook = Outlook { eye, sight };
        let mut out = SpaceDraws {
            gone: std::mem::take(&mut self.dims.travel.stale_spaces),
            frames: Vec::new(),
        };
        let world = self.dim.streamer.world();
        self.dim.spaces.paint(world, &mut out);
        #[cfg(feature = "factory")]
        {
            self.dim.spaces.paint_rotors(&mut out);
            (self.dim.spaces).paint_landmarks(&self.dim.streamer, &mut out);
        }
        let spaces = &mut self.dim.spaces;
        if let (Some(registry), Some(slots)) = (&spaces.registry, spaces.painter.slots()) {
            spaces.build_silhouettes.draw(
                eye,
                sight,
                &self.dim.streamer,
                &**registry,
                slots,
                &mut out,
            );
        }
        let seed = self.seed();
        self.dim
            .spaces
            .paint_frontier(&self.generator.preset, seed, &self.dim.streamer, &mut out);
        let hamlet_seed = self.hamlet_seed();
        self.dim
            .spaces
            .paint_hamlets(hamlet_seed, &self.dim.streamer, &mut out);
        out
    }
}
