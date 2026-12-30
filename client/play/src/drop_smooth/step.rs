//! 掉落物平滑跟踪的收包写入、64 位地面钳制与单步物理外推。

use super::{
    DropFeedItem, DropTrack, AGE_SNAP_S, DROP_FLAGS_MASK, MAX_EXTRAPOLATE_S, SLEEP_RESIDUAL_SQ,
    SMOOTH_RATE, SNAP_DIST_SQ, TERMINAL_FALL_SPEED,
};
use crate::remote_drops::RemoteDropEntry;
use crate::remote_life::{chunk, RemoteLife};
use mw_items::ItemRegistry;
use mw_mod_drops::ItemDrop;
use mw_scene::voxel::drops::drop_flags;
use mw_world::{BlockAccess, BlockPos, BlockRegistry, Coord, World};

pub(super) fn dist_sq(a: [f64; 3], b: [f64; 3]) -> f64 {
    let (dx, dy, dz) = (a[0] - b[0], a[1] - b[1], a[2] - b[2]);
    dx * dx + dy * dy + dz * dz
}

fn resolve_item_id(items: &ItemRegistry, raw: &str) -> u32 {
    let key = raw.strip_prefix("base:").unwrap_or(raw);
    items.id(key).map_or(u32::MAX, |id| id.0)
}

pub(super) fn apply_feed_item(
    state: &mut RemoteLife,
    items: &ItemRegistry,
    frame_version: u64,
    d: DropFeedItem,
) -> Option<u64> {
    let ver = d.version.max(frame_version);
    if state.drop_high_water.get(&d.id).is_some_and(|&hw| hw > ver)
        || state
            .drop_tracker
            .tracks
            .get(&d.id)
            .is_some_and(|t| t.version > ver)
    {
        return None;
    }
    let chunk_pos = chunk(d.pos_mm);
    let item_id = resolve_item_id(items, &d.item);
    let world = d.pos_mm.map(|n| n as f64 / 1000.0);
    let auth = if d.space_id.is_some() {
        d.local_pos_mm.map(|n| n as f64 / 1000.0)
    } else {
        world
    };
    let age_s = (f64::from(d.age_ms) / 1000.0) as f32;
    let delay_s = (f64::from(d.delay_ms) / 1000.0) as f32;
    let low_flags = d.flags & DROP_FLAGS_MASK;
    let sleeping = (low_flags & drop_flags::SLEEPING) != 0;
    let bounced = (low_flags & drop_flags::BOUNCED) != 0;
    let merged = (low_flags & drop_flags::MERGED) != 0;
    let extrap_vel = if sleeping { [0.0; 3] } else { d.vel };
    let rendered = match state.drop_tracker.tracks.get_mut(&d.id) {
        Some(t) => {
            let same_frame = t.dim == d.dim && t.space_id == d.space_id && t.frame == d.frame;
            if !same_frame || dist_sq(t.shown_pos, auth) > SNAP_DIST_SQ {
                t.shown_pos = auth;
                t.world_pos = world;
                t.age = age_s;
                t.bounce_pulse = bounced;
                t.merge_pulse = merged;
                t.flags = low_flags;
                t.impact_speed = d.impact_speed;
            } else {
                if (age_s - t.age).abs() > AGE_SNAP_S {
                    t.age = age_s;
                }
                t.bounce_pulse |= bounced;
                t.merge_pulse |= merged;
                t.flags = low_flags
                    | if t.bounce_pulse {
                        drop_flags::BOUNCED
                    } else {
                        0
                    }
                    | if t.merge_pulse { drop_flags::MERGED } else { 0 };
                t.impact_speed = if bounced {
                    d.impact_speed.max(t.impact_speed)
                } else {
                    d.impact_speed
                };
            }
            t.chunk = chunk_pos;
            t.version = ver;
            t.time_ms = d.time_ms;
            t.dim.clone_from(&d.dim);
            t.space_id = d.space_id;
            t.frame.clone_from(&d.frame);
            t.auth_pos = auth;
            t.auth_vel = d.vel;
            t.extrap_pos = auth;
            t.extrap_vel = extrap_vel;
            t.since_snap = 0.0;
            t.delay = delay_s;
            t.item = item_id;
            t.count = d.count;
            t.as_item_drop()
        }
        None => {
            let track = DropTrack {
                id: d.id,
                chunk: chunk_pos,
                version: ver,
                time_ms: d.time_ms,
                dim: d.dim.clone(),
                space_id: d.space_id,
                frame: d.frame.clone(),
                auth_pos: auth,
                auth_vel: d.vel,
                shown_pos: auth,
                world_pos: world,
                extrap_pos: auth,
                extrap_vel,
                since_snap: 0.0,
                age: age_s,
                delay: delay_s,
                flags: low_flags,
                bounce_pulse: bounced,
                merge_pulse: merged,
                impact_speed: d.impact_speed,
                item: item_id,
                count: d.count,
            };
            let drop = track.as_item_drop();
            state.drop_tracker.tracks.insert(d.id, track);
            drop
        }
    };
    let auth_drop = ItemDrop {
        id: d.id,
        pos: world,
        vel: d.vel,
        item: item_id,
        count: d.count,
        age: age_s,
        delay: delay_s,
    };
    state.drop_high_water.insert(d.id, ver);
    state.drops.insert(d.id, (chunk_pos, ver, rendered));
    state.drop_meta.insert(
        d.id,
        RemoteDropEntry {
            chunk: chunk_pos,
            version: ver,
            time_ms: d.time_ms,
            dim: d.dim,
            space_id: d.space_id,
            frame: d.frame,
            local_pos_mm: d.local_pos_mm,
            drop: auth_drop,
        },
    );
    Some(d.id)
}

fn clamp_to_ground(track: &mut DropTrack, world: &World, registry: &dyn BlockRegistry) {
    if track.space_id.is_some() || track.extrap_pos[1] >= track.auth_pos[1] {
        return;
    }
    let cx = track.extrap_pos[0].floor() as Coord;
    let cz = track.extrap_pos[2].floor() as Coord;
    let cy_top = track.auth_pos[1].floor() as Coord;
    let cy_bot = track.extrap_pos[1].floor() as Coord;
    let min_y = cy_top.saturating_sub(8).max(cy_bot);
    let mut cy = cy_top;
    while cy >= min_y {
        let Some(top_cell) = cy.checked_add(1) else {
            break;
        };
        let cell_top = top_cell as f64;
        if track.auth_pos[1] >= cell_top
            && track.extrap_pos[1] < cell_top
            && world
                .block(BlockPos::new(cx, cy, cz))
                .is_some_and(|id| registry.is_solid(id))
        {
            track.extrap_pos[1] = cell_top;
            if track.extrap_vel[1] < 0.0 {
                track.extrap_vel[1] = 0.0;
            }
            break;
        }
        let Some(next) = cy.checked_sub(1) else {
            break;
        };
        cy = next;
    }
}

pub(super) fn step_track(
    track: &mut DropTrack,
    dt: f32,
    g_vec: [f64; 3],
    frozen: bool,
    world: &World,
    registry: &dyn BlockRegistry,
) {
    if track.bounce_pulse {
        track.bounce_pulse = false;
    } else if (track.flags & drop_flags::BOUNCED) != 0 || track.impact_speed != 0.0 {
        track.flags &= !drop_flags::BOUNCED;
        track.impact_speed = 0.0;
    }
    if track.merge_pulse {
        track.merge_pulse = false;
    } else {
        track.flags &= !drop_flags::MERGED;
    }
    let sleeping = (track.flags & drop_flags::SLEEPING) != 0;
    let on_ground = (track.flags & drop_flags::ON_GROUND) != 0;
    let in_fluid = (track.flags & drop_flags::IN_FLUID) != 0;
    let step = (MAX_EXTRAPOLATE_S - track.since_snap).clamp(0.0, dt);
    track.since_snap = (track.since_snap + dt).min(MAX_EXTRAPOLATE_S);
    if sleeping {
        track.extrap_pos = track.auth_pos;
        track.extrap_vel = [0.0; 3];
    } else if step > 0.0 {
        let s = f64::from(step);
        let mut v = track.extrap_vel.map(f64::from);
        if track.space_id.is_none() && !on_ground && !in_fluid {
            for i in 0..3 {
                v[i] += g_vec[i] * s;
            }
            let g_mag_sq = g_vec[0] * g_vec[0] + g_vec[1] * g_vec[1] + g_vec[2] * g_vec[2];
            if g_mag_sq > 0.0 {
                let g_mag = g_mag_sq.sqrt();
                let v_along = (v[0] * g_vec[0] + v[1] * g_vec[1] + v[2] * g_vec[2]) / g_mag;
                if v_along > TERMINAL_FALL_SPEED {
                    let excess = (v_along - TERMINAL_FALL_SPEED) / g_mag;
                    for i in 0..3 {
                        v[i] -= g_vec[i] * excess;
                    }
                }
            }
            track.extrap_vel = v.map(|c| c as f32);
        }
        for (pos, vel) in track.extrap_pos.iter_mut().zip(v) {
            *pos += vel * s;
        }
        clamp_to_ground(track, world, registry);
    }
    if dist_sq(track.shown_pos, track.auth_pos) > SNAP_DIST_SQ {
        track.shown_pos = track.auth_pos;
        track.extrap_pos = track.auth_pos;
        track.extrap_vel = if sleeping { [0.0; 3] } else { track.auth_vel };
    } else if dt > 0.0 {
        let alpha = 1.0 - (-f64::from(dt) * SMOOTH_RATE).exp();
        for i in 0..3 {
            track.shown_pos[i] += (track.extrap_pos[i] - track.shown_pos[i]) * alpha;
        }
        if sleeping && dist_sq(track.shown_pos, track.extrap_pos) < SLEEP_RESIDUAL_SQ {
            track.shown_pos = track.extrap_pos;
        }
    }
    if track.space_id.is_none() {
        track.world_pos = track.shown_pos;
    }
    if !frozen {
        track.age += dt;
    }
}
