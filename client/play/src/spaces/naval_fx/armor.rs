//! 稀疏装甲损伤与舱室进水观察器：不触碰 `armor_draw*`，只读 `Fleet::armor_state` 与 `status`。

use super::flood_water::{interior, surface, WaterTile};
use super::{ArmorFxCue, ArmorFxKind, NavalFxCue, NavalFxHost, NavalFxKind};
use crate::spaces::draw::placement;
use crate::spaces::fleet::Yard;
use glam::{DVec3, Vec3};
use mw_fleet::{ArmorState, SeamId};
use mw_scene::voxel::Placement;
use mw_space_store::{Snapshot, SpaceKey, Spaces};
use mw_world::Registry;
use std::collections::{BTreeMap, BTreeSet};

const DENT_QUANT_SCALE: f32 = 1000.0;
const FX_DENT_STEP: i16 = 25;
const FLOOD_VISIBLE_MIN: f32 = 0.005;
const FLOOD_RUSH_START: f32 = 0.01;
const FLOOD_RUSH_DELTA: f32 = 0.03;
const FLOOD_LAP_MIN: f32 = 0.04;
const FLOOD_LAP_INTERVAL: f32 = 3.2;

#[derive(Default)]
pub(super) struct ArmorSeen {
    last_rev: u64,
    last_sig: (usize, usize, usize, usize),
    last_dents: BTreeMap<[i32; 3], i16>,
    last_severed: BTreeSet<SeamId>,
}

/// 上次算船舱时的方块快照和舱内空格子。
type Hold = (Snapshot, Vec<([i32; 3], bool)>);

#[derive(Default)]
pub(super) struct FloodSeen {
    last_pct: f32,
    lap_cd: f32,
    /// 上次算舱室时的方块和结果，方块没动过就不重算。
    hold: Option<Hold>,
}

pub(super) struct FloodVisual {
    pub(super) place: Placement,
    pub(super) water: Vec<WaterTile>,
    pub(super) pct: f32,
    pub(super) seed: u32,
}

fn state_sig(state: &ArmorState) -> (usize, usize, usize, usize) {
    (
        state.cells().len(),
        state.seam_damages().len(),
        state.severed_seams().len(),
        state.patch_anchors().len(),
    )
}

fn cell_world(place: Placement, cell: [i32; 3]) -> DVec3 {
    place.at
        + place.turn
            * DVec3::new(
                cell[0] as f64 + 0.5,
                cell[1] as f64 + 0.5,
                cell[2] as f64 + 0.5,
            )
}

fn world_normal(place: Placement, offset: [f32; 3]) -> Vec3 {
    let raw = Vec3::from_array(offset);
    let n = if raw.length_squared() > 1e-4 {
        raw.normalize()
    } else {
        Vec3::Y
    };
    (place.turn * n.as_dvec3()).as_vec3().normalize_or_zero()
}

impl NavalFxHost {
    pub(super) fn observe_vehicles(
        &mut self,
        yard: &Yard,
        spaces: &Spaces,
        _registry: &Registry,
        dt: f32,
    ) {
        let dt = if dt.is_finite() { dt.max(0.0) } else { 0.0 };
        let live: BTreeSet<SpaceKey> = yard.fleet.keys().collect();
        self.armor_seen.retain(|k, _| live.contains(k));
        self.flood_seen.retain(|k, _| live.contains(k));
        self.flood_visuals.clear();

        for key in live {
            let Some(pose) = yard.fleet.shown(key) else {
                continue;
            };
            let place = placement(&pose);
            self.observe_armor_one(yard, spaces, key, place);
            self.observe_flood_one(yard, spaces, key, place, dt);
        }
    }

    fn observe_armor_one(&mut self, yard: &Yard, spaces: &Spaces, key: SpaceKey, place: Placement) {
        let Some(raw) = yard.fleet.armor_state(key) else {
            return;
        };
        if raw.is_clean() && !self.armor_seen.contains_key(&key) {
            return;
        }
        let stamp = (raw.rev(), state_sig(raw));
        if let Some(seen) = self.armor_seen.get(&key) {
            if (seen.last_rev, seen.last_sig) == stamp {
                return;
            }
        }
        let Some(space) = spaces.get(key) else {
            return;
        };
        let Some(view) = yard.fleet.armor_view(key, space, &yard.catalog) else {
            return;
        };
        let seam_cells: BTreeMap<SeamId, [i32; 3]> =
            view.seams.iter().map(|m| (m.seam, m.cell)).collect();
        let (prev_dents, prev_severed) = self
            .armor_seen
            .get(&key)
            .map(|s| (s.last_dents.clone(), s.last_severed.clone()))
            .unwrap_or_default();

        let mut next_dents = BTreeMap::new();
        let mut pending = Vec::new();
        for (&cell, dmg) in view.state.cells() {
            next_dents.insert(cell, dmg.dent_q);
            let prev = prev_dents.get(&cell).copied().unwrap_or(0);
            let delta = dmg.dent_q.saturating_sub(prev).abs();
            if delta >= FX_DENT_STEP {
                let at = cell_world(place, cell);
                let normal = world_normal(place, dmg.normal_offset);
                let intensity = (f32::from(delta) / DENT_QUANT_SCALE).clamp(0.15, 1.0);
                pending.push(ArmorFxCue {
                    space: key,
                    at,
                    normal,
                    kind: ArmorFxKind::Spark,
                    intensity,
                });
                if dmg.strain_q >= 350 || dmg.dent_q.unsigned_abs() >= 400 {
                    let smoke_i = (f32::from(dmg.strain_q) / DENT_QUANT_SCALE).clamp(0.25, 1.0);
                    pending.push(ArmorFxCue {
                        space: key,
                        at,
                        normal,
                        kind: ArmorFxKind::Smoke,
                        intensity: smoke_i,
                    });
                }
            }
        }
        for &seam in view.state.severed_seams() {
            if !prev_severed.contains(&seam) {
                let target = seam_cells
                    .get(&seam)
                    .copied()
                    .or_else(|| next_dents.keys().next().copied())
                    .unwrap_or([0; 3]);
                pending.push(ArmorFxCue {
                    space: key,
                    at: cell_world(place, target),
                    normal: (place.turn * Vec3::Y.as_dvec3())
                        .as_vec3()
                        .normalize_or_zero(),
                    kind: ArmorFxKind::SeamBurst,
                    intensity: 1.0,
                });
            }
        }
        self.armor_seen.insert(
            key,
            ArmorSeen {
                last_rev: stamp.0,
                last_sig: stamp.1,
                last_dents: next_dents,
                last_severed: view.state.severed_seams().clone(),
            },
        );
        for cue in pending {
            self.consume_armor_cue(cue);
        }
    }

    fn observe_flood_one(
        &mut self,
        yard: &Yard,
        spaces: &Spaces,
        key: SpaceKey,
        place: Placement,
        dt: f32,
    ) {
        let Some(status) = yard.fleet.status(key) else {
            return;
        };
        let tel_pct = if status.telemetry.flood_pct.is_finite() {
            status.telemetry.flood_pct
        } else {
            0.0
        };
        let raw_pct = if status.flood.is_finite() {
            status.flood
        } else {
            0.0
        };
        let pct = tel_pct.max(raw_pct).clamp(0.0, 1.0);
        let Some(space) = spaces.get(key) else {
            return;
        };
        let entry = self.flood_seen.entry(key).or_default();
        let prev = entry.last_pct;
        entry.last_pct = pct;
        entry.lap_cd = (entry.lap_cd - dt).max(0.0);
        if pct < FLOOD_VISIBLE_MIN {
            return;
        }
        let now = space.snapshot();
        if !entry.hold.as_ref().is_some_and(|(was, _)| was.same(&now)) {
            let solid: Vec<[i32; 3]> = space
                .cells()
                .iter()
                .map(|(p, _)| [p.x as i32, p.y as i32, p.z as i32])
                .collect();
            entry.hold = Some((now, interior(&solid)));
        }
        let water = entry
            .hold
            .as_ref()
            .map_or_else(Vec::new, |(_, cells)| surface(cells, pct));
        // 没有围得住水的舱（船板、散架的残骸）就什么都不画，也不溅水。
        if water.is_empty() {
            return;
        }
        let sum = water
            .iter()
            .fold(DVec3::ZERO, |sum, t| sum + cell_world(place, t.cell));
        let at = (sum / water.len() as f64).to_array();
        self.flood_visuals.push(FloodVisual {
            place,
            water,
            pct,
            seed: key.0,
        });

        let started = prev < FLOOD_RUSH_START && pct >= FLOOD_RUSH_START;
        let surged = pct - prev >= FLOOD_RUSH_DELTA;
        if started || surged {
            entry.lap_cd = FLOOD_LAP_INTERVAL;
            self.emit(
                NavalFxCue {
                    kind: NavalFxKind::FloodRush,
                    at,
                    dir: [0.0, 1.0, 0.0],
                    intensity: (0.45 + pct * 0.55).clamp(0.35, 1.0),
                    space: key.0,
                    heavy: pct >= 0.35,
                },
                true,
            );
        } else if pct >= FLOOD_LAP_MIN && entry.lap_cd == 0.0 {
            entry.lap_cd = (FLOOD_LAP_INTERVAL - pct * 1.1).max(1.8);
            self.emit(
                NavalFxCue {
                    kind: NavalFxKind::FloodLap,
                    at,
                    dir: [0.0, 1.0, 0.0],
                    intensity: (0.25 + pct * 0.5).clamp(0.25, 0.85),
                    space: key.0,
                    heavy: false,
                },
                false,
            );
        }
    }
}
