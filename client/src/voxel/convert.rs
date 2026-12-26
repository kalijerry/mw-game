//! Conversion from a mesher's vertices to [`ChunkVertex`] data.
//!
//! A mesher that emits four vertices per quad (any order, any diagonal) can
//! hand its fields over as [`RawVertex`] and get texture corners that keep side
//! faces upright. The glue that maps a concrete world mesher's type onto
//! [`RawVertex`] lives in the client session layer, so this crate stays free
//! of world types.
use crate::voxel::mesh::MeshPart;
use crate::voxel::vertex::{flags, ChunkVertex, FASTEST_FLOW, FINE_UV_STEPS};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RawVertex {
    pub pos: [f32; 3],
    /// Face index in the order of [`crate::voxel::vertex::NORMALS`].
    pub face: u8,
    pub texture: u16,
    pub ao: u8,
    pub sky_light: u8,
    pub block_light: u8,
    pub flags: u8,
    /// Tile coordinates for cards, flames and faces marked [`flags::FINE_UV`].
    /// Water surfaces carry flow along +X and +Z instead.
    pub uv: [f32; 2],
}

/// Axis and sign that grows to the right when looking at a face from outside.
fn right_axis(face: u8) -> (usize, f32) {
    match face {
        0 => (2, -1.), // +X face: right is -Z
        1 => (2, 1.),
        4 => (0, 1.),
        5 => (0, -1.),
        _ => (0, 1.), // top and bottom faces: u along +X, v along +Z
    }
}

/// Keep supplied coordinates in 1/32 tile steps, including the integer part
/// of `u` where grass cards keep their level (see [`card_rank`]).
fn uv_vertex(v: &RawVertex) -> ChunkVertex {
    let step = |c: f32| (c * FINE_UV_STEPS).round().clamp(0., 255.) as u8;
    ChunkVertex {
        pos: v.pos,
        normal: v.face,
        u: step(v.uv[0]),
        v: step(v.uv[1]),
        tile: v.texture,
        block_light: v.block_light,
        sky_light: v.sky_light,
        ao: v.ao.min(3),
        flags: v.flags | flags::FINE_UV,
    }
}

/// A flow of `speed` blocks per second as a signed byte, full at [`FASTEST_FLOW`].
fn flow_step(speed: f32) -> u8 {
    (speed / FASTEST_FLOW * 127.).round().clamp(-127., 127.) as i8 as u8
}

/// The cover level from which on a grass card is drawn, 1 to 3. Tall plants are
/// always drawn and have 4; leaf clumps and petals have 0.
pub fn card_rank(v: &ChunkVertex) -> u8 {
    v.u / FINE_UV_STEPS as u8
}

/// Builds a part from quads (four consecutive vertices each) and a triangle
/// list. Unless supplied, texture coordinates are derived from positions: `u`
/// grows to the right and `v` downwards on side faces, and along +X and +Z on
/// top and bottom faces, both starting at 0 in the quad's own corner. A quad
/// spanning several blocks therefore repeats the tile once per block. A
/// trailing incomplete group gets zeros.
pub fn to_part(vertices: &[RawVertex], indices: &[u32]) -> MeshPart {
    let mut out = Vec::with_capacity(vertices.len());
    for quad in vertices.chunks(4) {
        let bits = quad[0].flags;
        let supplied = bits & (flags::FINE_UV | flags::LIQUID) == flags::FINE_UV;
        if supplied || flags::is_card(bits) || flags::is_flame(bits) {
            out.extend(quad.iter().map(uv_vertex));
            continue;
        }
        let whole = quad.len() == 4;
        let face = quad[0].face;
        let (u_axis, u_sign, v_axis, v_sign) = match face {
            2 | 3 => (0, 1., 2, 1.),
            _ => {
                let (a, s) = right_axis(face);
                (a, s, 1, -1.)
            }
        };
        let low = |axis: usize, sign: f32| {
            quad.iter()
                .map(|v| v.pos[axis] * sign)
                .fold(f32::MAX, f32::min)
        };
        let (min_u, min_v) = (low(u_axis, u_sign), low(v_axis, v_sign));
        // A quad that is not a block-aligned merge (a box of a multi-box model)
        // keeps its place inside the cell in 1/32 steps, so a narrow box samples
        // its own strip of the tile instead of collapsing to one texel.
        let fine = quad.len() == 4
            && quad
                .iter()
                .any(|v| v.pos.iter().any(|c| (c - c.round()).abs() > 1e-4));
        let steps = if fine { FINE_UV_STEPS } else { 1. };
        let (min_u, min_v) = if fine {
            (min_u.floor(), min_v.floor())
        } else {
            (min_u, min_v)
        };
        let coord = |v: &RawVertex, axis: usize, sign: f32, min: f32| {
            if whole {
                (((v.pos[axis] * sign - min) * steps).round() as i64).clamp(0, 255) as u8
            } else {
                0
            }
        };
        // At the edge of an ice sheet some corners of a water top are no liquid surface.
        let flows = |v: &RawVertex| v.flags & (flags::LIQUID | flags::EMISSIVE) == flags::LIQUID;
        let water = quad.iter().any(flows);
        let extra = if fine { flags::FINE_UV } else { 0 };
        for v in quad {
            let ([u, v_down], extra) = if flows(v) {
                (v.uv.map(flow_step), extra)
            } else if water {
                // The liquid corners take their texture from the position, so these do too.
                let step = |c: f32| c.round().clamp(0., 255.) as u8;
                ([step(v.pos[0]), step(v.pos[2])], 0)
            } else {
                let u = coord(v, u_axis, u_sign, min_u);
                ([u, coord(v, v_axis, v_sign, min_v)], extra)
            };
            out.push(ChunkVertex {
                pos: v.pos,
                normal: v.face,
                u,
                v: v_down,
                tile: v.texture,
                block_light: v.block_light,
                sky_light: v.sky_light,
                ao: v.ao.min(3),
                flags: v.flags | extra,
            });
        }
    }
    MeshPart {
        vertices: out,
        indices: indices.to_vec(),
    }
}

#[cfg(test)]
mod tests;
