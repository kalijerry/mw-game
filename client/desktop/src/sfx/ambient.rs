//! 生态环境音景：洞穴深层回响、水下低通氛围、荒漠风沙、冰面受压咯吱与冰晶簇风铃。

use mw_audio::{fine_surface_key, Backend, Channel, Mixer, SoundDef, Surroundings};
use mw_world::{coord, BlockPos, Coord};

/// 全部生态音景定义：`(ID, 冷却毫秒, 最大听距)`。
const AMBIENT_SOUNDS: &[(&str, u32, Option<f32>)] = &[
    ("base:ambient.cave_echo", 3_000, None),
    ("base:ambient.underwater", 2_500, None),
    ("base:ambient.desert_wind", 2_500, None),
    ("base:ambient.ice_creak", 2_000, Some(24.0)),
    ("base:ambient.ice_chime", 2_000, Some(24.0)),
];

/// 把环境音景元数据登记进混音器开放表。
pub(super) fn register(mixer: &mut Mixer) {
    let reg = mixer.registry_mut();
    for &(id, cooldown_ms, max_distance) in AMBIENT_SOUNDS {
        if reg.get(id).is_some() {
            continue;
        }
        let mut def = SoundDef::new(id, Channel::Ambient);
        def.cooldown_ms = cooldown_ms;
        def.max_distance = max_distance;
        let _ = reg.register(def);
    }
}

fn is_ice(name: &str) -> bool {
    matches!(
        fine_surface_key(name),
        Some("ice" | "packed_ice" | "blue_ice" | "frosted_ice")
    )
}

fn is_packed_ice(name: &str) -> bool {
    fine_surface_key(name) == Some("packed_ice")
}

fn is_water(name: &str) -> bool {
    let n = name.rsplit(':').next().unwrap_or(name);
    n == "water" || n.starts_with("water_flow")
}

fn is_ice_crystal(name: &str) -> bool {
    let n = name.rsplit(':').next().unwrap_or(name);
    n.split('_').any(|t| t == "crystal" || t == "amethyst")
        || fine_surface_key(n) == Some("frosted_ice")
}

/// 查找附近满足“本身为冰、水平四邻环冰、上方空气、下方水”的冰面受压咯吱位置。
///
/// `cell` 返回 `None` 表示区块未加载，`Some(None)` 表示已加载空气，`Some(Some(name))` 表示非空气方块名。
pub(super) fn find_ice_creak_pos<'a>(
    origin: BlockPos,
    cell: impl Fn(BlockPos) -> Option<Option<&'a str>>,
) -> Option<BlockPos> {
    for dx in -2..=2 {
        for dz in -2..=2 {
            for dy in -2..=1 {
                let p = BlockPos::new(
                    origin.x + coord(dx),
                    origin.y + coord(dy),
                    origin.z + coord(dz),
                );
                if !matches!(cell(p), Some(Some(name)) if is_ice(name)) {
                    continue;
                }
                let above = BlockPos::new(p.x, p.y + 1, p.z);
                let below = BlockPos::new(p.x, p.y - 1, p.z);
                if !matches!(cell(above), Some(None)) {
                    continue;
                }
                if !matches!(cell(below), Some(Some(name)) if is_water(name)) {
                    continue;
                }
                let ringed = [(1, 0), (-1, 0), (0, 1), (0, -1)]
                    .into_iter()
                    .all(|(ox, oz)| {
                        let nb = BlockPos::new(p.x + coord(ox), p.y, p.z + coord(oz));
                        matches!(cell(nb), Some(Some(name)) if is_ice(name))
                    });
                if ringed {
                    return Some(p);
                }
            }
        }
    }
    None
}

/// 查找附近满足“本身为冰晶簇/紫晶簇/脆冰且正下方为浮冰”的风铃发声位置。
pub(super) fn find_ice_chime_pos<'a>(
    origin: BlockPos,
    cell: impl Fn(BlockPos) -> Option<Option<&'a str>>,
) -> Option<BlockPos> {
    for dx in -2..=2 {
        for dz in -2..=2 {
            for dy in -2..=2 {
                let p = BlockPos::new(
                    origin.x + coord(dx),
                    origin.y + coord(dy),
                    origin.z + coord(dz),
                );
                if !matches!(cell(p), Some(Some(name)) if is_ice_crystal(name)) {
                    continue;
                }
                let below = BlockPos::new(p.x, p.y - 1, p.z);
                if matches!(cell(below), Some(Some(name)) if is_packed_ice(name)) {
                    return Some(p);
                }
            }
        }
    }
    None
}

fn mix64(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// 跨帧生态音景调度状态。
#[derive(Default)]
pub(super) struct AmbientHost {
    loop_wait_ms: i32,
    ice_wait_ms: i32,
    step: u64,
}

impl AmbientHost {
    /// 推进一帧环境音景并向混音器发射命中的音景提示。
    #[allow(clippy::too_many_arguments)]
    pub(super) fn update<'a>(
        &mut self,
        dt_ms: u32,
        eye: [f64; 3],
        biome: Option<&str>,
        around: Surroundings,
        enclosure: f32,
        cell: impl Fn(BlockPos) -> Option<Option<&'a str>>,
        mixer: &mut Mixer,
        backend: &mut dyn Backend,
    ) {
        self.loop_wait_ms = self.loop_wait_ms.saturating_sub(dt_ms as i32);
        self.ice_wait_ms = self.ice_wait_ms.saturating_sub(dt_ms as i32);
        if self.loop_wait_ms <= 0 {
            if around.underwater {
                mixer.emit_id(
                    "base:ambient.underwater",
                    Channel::Ambient,
                    None,
                    0.55,
                    1.0,
                    backend,
                );
                self.loop_wait_ms = 2_800;
            } else if enclosure >= 0.45 {
                let vol = ((enclosure - 0.3) * 0.85).clamp(0.25, 0.65);
                mixer.emit_id(
                    "base:ambient.cave_echo",
                    Channel::Ambient,
                    None,
                    vol,
                    1.0,
                    backend,
                );
                self.loop_wait_ms = 4_200;
            } else if matches!(biome, Some("red_sand" | "scrub" | "gravel_flat"))
                && !around.sheltered
            {
                mixer.emit_id(
                    "base:ambient.desert_wind",
                    Channel::Ambient,
                    None,
                    0.48,
                    1.0,
                    backend,
                );
                self.loop_wait_ms = 3_000;
            } else {
                self.loop_wait_ms = 500;
            }
        }
        if self.ice_wait_ms <= 0 {
            self.step = self.step.wrapping_add(1);
            let h = mix64(self.step);
            let origin = BlockPos::new(
                eye[0].floor() as Coord,
                eye[1].floor() as Coord,
                eye[2].floor() as Coord,
            );
            if h.is_multiple_of(3) {
                if let Some(pos) = find_ice_creak_pos(origin, &cell) {
                    let at = [pos.x as f64 + 0.5, pos.y as f64 + 0.5, pos.z as f64 + 0.5];
                    mixer.emit_id(
                        "base:ambient.ice_creak",
                        Channel::Ambient,
                        Some(at),
                        0.55,
                        1.0,
                        backend,
                    );
                } else if let Some(pos) = find_ice_chime_pos(origin, &cell) {
                    let at = [pos.x as f64 + 0.5, pos.y as f64 + 0.5, pos.z as f64 + 0.5];
                    mixer.emit_id(
                        "base:ambient.ice_chime",
                        Channel::Ambient,
                        Some(at),
                        0.45,
                        1.0,
                        backend,
                    );
                }
            }
            self.ice_wait_ms = 2_400 + (h % 3_000) as i32;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ice_creak_and_chime_predicates_match_contract() {
        let origin = BlockPos::new(0, 64, 0);
        let creak = find_ice_creak_pos(origin, |p| {
            if p.y == 63 && p.x == 0 && p.z == 0 {
                return Some(Some("base:water"));
            }
            if p.y == 64 && p.x.abs() <= 1 && p.z.abs() <= 1 {
                return Some(Some("base:ice"));
            }
            if p.y == 65 && p.x == 0 && p.z == 0 {
                return Some(None);
            }
            Some(None)
        });
        assert_eq!(creak, Some(BlockPos::new(0, 64, 0)));
        // 未加载区块不可误判为空气。
        let unloaded = find_ice_creak_pos(origin, |p| {
            if p.y == 63 && p.x == 0 && p.z == 0 {
                return Some(Some("base:water"));
            }
            if p.y == 64 && p.x.abs() <= 1 && p.z.abs() <= 1 {
                return Some(Some("base:ice"));
            }
            None
        });
        assert_eq!(unloaded, None);

        let chime = find_ice_chime_pos(origin, |p| {
            if p == BlockPos::new(1, 63, 0) {
                return Some(Some("base:pack_ice"));
            }
            if p == BlockPos::new(1, 64, 0) {
                return Some(Some("base:amethyst_cluster"));
            }
            Some(None)
        });
        assert_eq!(chime, Some(BlockPos::new(1, 64, 0)));
    }
}
