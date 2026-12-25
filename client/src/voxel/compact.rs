//! 12-byte (96-bit) compact chunk vertex prototype and geometry format abstraction.
//!
//! Keeps the existing 20-byte [`ChunkVertex`] contract untouched as [`LegacyVertexFormat`]
//! (the default fallback [`DefaultGeometryFormat`]). All encoded bytes are little-endian
//! and every field lives entirely inside one `u32` word (no cross-word bit splits).
//!
//! Word layout (`[u32; 3]`, 96 bits total):
//! - `words[0]`: `pos_x` `[0..11]` | `pos_y` `[11..22]` | `block_light` `[22..27]` | `sky_light` `[27..32]`
//! - `words[1]`: `pos_z` `[0..11]` | `tile` `[11..24]` | `normal` `[24..32]`
//! - `words[2]`: `u` `[0..8]` | `v` `[8..16]` | `ao` `[16..18]` | `flags` `[18..32]`
//!
//! `flags` holds the 6 legacy flags in bits `0..6` and 8 reserved flag bits in `6..14`.

mod format;
pub use format::{CompactVertexFormat, DefaultGeometryFormat, GeometryFormat, LegacyVertexFormat};

use crate::voxel::vertex::ChunkVertex;
use std::fmt;

/// Encoded byte size of one [`CompactVertex`].
pub const COMPACT_VERTEX_BYTES: usize = 12;
/// Fixed-point position steps per block (`1/64` block resolution).
pub const POS_STEPS: i32 = 64;
/// Bit width of each quantized local position axis.
pub const POS_BITS: u32 = 11;
/// Mask for one 11-bit quantized position axis (`0..=2047`).
pub const POS_MASK: u32 = (1 << POS_BITS) - 1;
/// Zero-point bias for quantized local coordinates (`0.0 -> 512`, `16.0 -> 1536`).
pub const POS_BIAS: i32 = 512;
/// Minimum representable local coordinate in blocks (covers `-1.0` overhang with margin).
pub const POS_MIN: f32 = -POS_BIAS as f32 / POS_STEPS as f32;
/// Maximum representable local coordinate in blocks (covers `17.0` overhang with margin).
pub const POS_MAX: f32 = (POS_MASK as i32 - POS_BIAS) as f32 / POS_STEPS as f32;
/// Bit width of the resident texture layer index (`0..=8191`, four 2048-layer pages).
pub const TILE_BITS: u32 = 13;
/// Maximum representable texture layer index in [`CompactVertex`].
pub const TILE_MASK: u16 = (1 << TILE_BITS) - 1;
/// Bit width of each quantized light channel (`0..=31`).
pub const LIGHT_BITS: u32 = 5;
/// Maximum quantized light code (`31`).
pub const LIGHT_MASK: u32 = (1 << LIGHT_BITS) - 1;
/// Bit width of legacy flags inherited from [`crate::voxel::vertex::flags`].
pub const LEGACY_FLAG_BITS: u32 = 6;
/// Mask for the 6 legacy flag bits (`0x003F`).
pub const LEGACY_FLAG_MASK: u16 = (1 << LEGACY_FLAG_BITS) - 1;
/// Total bit width of `flags` stored in `words[2]`.
pub const FLAG_BITS: u32 = 14;
/// Mask for all 14 flag bits (`0x3FFF`).
pub const FLAG_MASK: u16 = (1 << FLAG_BITS) - 1;
/// Number of reserved flag bits beyond the 6 legacy flags.
pub const RESERVED_FLAG_BITS: u32 = FLAG_BITS - LEGACY_FLAG_BITS;
/// Mask for the 8 reserved flag bits (`0x3FC0`).
pub const RESERVED_FLAG_MASK: u16 = FLAG_MASK & !LEGACY_FLAG_MASK;

const POS_X_SHIFT: u32 = 0;
const POS_Y_SHIFT: u32 = 11;
const BLOCK_LIGHT_SHIFT: u32 = 22;
const SKY_LIGHT_SHIFT: u32 = 27;

const POS_Z_SHIFT: u32 = 0;
const TILE_SHIFT: u32 = 11;
const NORMAL_SHIFT: u32 = 24;

const U_SHIFT: u32 = 0;
const V_SHIFT: u32 = 8;
const AO_SHIFT: u32 = 16;
const FLAGS_SHIFT: u32 = 18;

/// Error returned when encoding or decoding vertices through [`GeometryFormat`].
#[derive(Clone, Debug, PartialEq)]
pub enum CompactError {
    /// A position component is NaN or infinite.
    NonFinitePos {
        /// Axis index (`0 = x`, `1 = y`, `2 = z`).
        axis: usize,
        /// Rejected input coordinate.
        value: f32,
    },
    /// A position component lies outside [`POS_MIN`]..=[`POS_MAX`].
    PosOutOfRange {
        /// Axis index (`0 = x`, `1 = y`, `2 = z`).
        axis: usize,
        /// Rejected input coordinate.
        value: f32,
    },
    /// Texture index exceeds [`TILE_MASK`] (`8191`).
    TileOutOfRange(u16),
    /// Input `ChunkVertex::flags` used bits above the 6 legacy flag bits.
    LegacyFlagsOutOfRange(u8),
    /// Byte slice length is not a multiple of the format's vertex stride.
    BadByteLength {
        /// Actual byte length.
        got: usize,
        /// Expected byte stride per vertex.
        stride: usize,
    },
}

impl fmt::Display for CompactError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFinitePos { axis, value } => {
                write!(f, "non-finite vertex pos[{axis}] = {value}")
            }
            Self::PosOutOfRange { axis, value } => {
                write!(
                    f,
                    "vertex pos[{axis}] = {value} outside [{POS_MIN}, {POS_MAX}]"
                )
            }
            Self::TileOutOfRange(tile) => {
                write!(f, "vertex tile {tile} exceeds {TILE_MASK}")
            }
            Self::LegacyFlagsOutOfRange(flags) => {
                write!(f, "vertex flags 0x{flags:02x} exceeds legacy 6-bit mask")
            }
            Self::BadByteLength { got, stride } => {
                write!(f, "byte length {got} is not a multiple of stride {stride}")
            }
        }
    }
}

impl std::error::Error for CompactError {}

/// Quantizes one local coordinate to an 11-bit `1/64`-block code.
///
/// Uses `floor(v * 64 + 0.5)` in `f64` so rounding is strictly shift-invariant modulo
/// chunk size `16` (`16 * 64 = 1024` exact steps), keeping shared seam vertices aligned.
#[inline]
fn quantize_axis(v: f32) -> Option<i64> {
    v.is_finite()
        .then(|| (f64::from(v) * f64::from(POS_STEPS) + 0.5).floor() as i64 + i64::from(POS_BIAS))
}

#[inline]
fn dequantize_axis(q: u32) -> f32 {
    (q as i32 - POS_BIAS) as f32 / POS_STEPS as f32
}

#[inline]
fn quantize_light(v: u8) -> u32 {
    ((u32::from(v) * LIGHT_MASK + 127) / 255).min(LIGHT_MASK)
}

#[inline]
fn dequantize_light(q: u32) -> u8 {
    ((q * 255 + (LIGHT_MASK / 2)) / LIGHT_MASK) as u8
}

/// Bit-exact 12-byte (96-bit) packed voxel vertex.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CompactVertex {
    /// Three little-endian 32-bit words packing every vertex attribute.
    pub words: [u32; 3],
}

impl CompactVertex {
    /// Encodes `v` with zeroed reserved flags, failing on out-of-range inputs.
    pub fn try_encode(v: &ChunkVertex) -> Result<Self, CompactError> {
        Self::try_encode_with_flags(v, 0)
    }

    /// Encodes `v` and stores `reserved_flags` into the 8 reserved bits (`6..14`).
    pub fn try_encode_with_flags(
        v: &ChunkVertex,
        reserved_flags: u8,
    ) -> Result<Self, CompactError> {
        let mut q = [0u32; 3];
        for (axis, &coord) in v.pos.iter().enumerate() {
            let Some(step) = quantize_axis(coord) else {
                return Err(CompactError::NonFinitePos { axis, value: coord });
            };
            if !(0..=i64::from(POS_MASK)).contains(&step) {
                return Err(CompactError::PosOutOfRange { axis, value: coord });
            }
            q[axis] = step as u32;
        }
        if v.tile > TILE_MASK {
            return Err(CompactError::TileOutOfRange(v.tile));
        }
        if u16::from(v.flags) & !LEGACY_FLAG_MASK != 0 {
            return Err(CompactError::LegacyFlagsOutOfRange(v.flags));
        }
        let flags14 = u32::from(v.flags) | (u32::from(reserved_flags) << LEGACY_FLAG_BITS);
        Ok(Self::pack_raw(q, v, flags14))
    }

    /// Encodes `v` by clamping position and tile to representable bounds.
    pub fn encode_clamped(v: &ChunkVertex) -> Self {
        let q = v.pos.map(|coord| {
            quantize_axis(coord)
                .unwrap_or(i64::from(POS_BIAS))
                .clamp(0, i64::from(POS_MASK)) as u32
        });
        let tile = v.tile.min(TILE_MASK);
        let flags14 = u32::from(v.flags) & u32::from(LEGACY_FLAG_MASK);
        let clamped = ChunkVertex { tile, ..*v };
        Self::pack_raw(q, &clamped, flags14)
    }

    fn pack_raw(q: [u32; 3], v: &ChunkVertex, flags14: u32) -> Self {
        let w0 = (q[0] << POS_X_SHIFT)
            | (q[1] << POS_Y_SHIFT)
            | (quantize_light(v.block_light) << BLOCK_LIGHT_SHIFT)
            | (quantize_light(v.sky_light) << SKY_LIGHT_SHIFT);
        let w1 = (q[2] << POS_Z_SHIFT)
            | (u32::from(v.tile) << TILE_SHIFT)
            | (u32::from(v.normal) << NORMAL_SHIFT);
        let w2 = (u32::from(v.u) << U_SHIFT)
            | (u32::from(v.v) << V_SHIFT)
            | (u32::from(v.ao & 3) << AO_SHIFT)
            | (flags14 << FLAGS_SHIFT);
        Self {
            words: [w0, w1, w2],
        }
    }

    /// Decodes back into the canonical [`ChunkVertex`] representation.
    pub fn decode(&self) -> ChunkVertex {
        let [w0, w1, w2] = self.words;
        ChunkVertex {
            pos: [
                dequantize_axis((w0 >> POS_X_SHIFT) & POS_MASK),
                dequantize_axis((w0 >> POS_Y_SHIFT) & POS_MASK),
                dequantize_axis((w1 >> POS_Z_SHIFT) & POS_MASK),
            ],
            normal: ((w1 >> NORMAL_SHIFT) & 0xFF) as u8,
            u: ((w2 >> U_SHIFT) & 0xFF) as u8,
            v: ((w2 >> V_SHIFT) & 0xFF) as u8,
            tile: ((w1 >> TILE_SHIFT) & u32::from(TILE_MASK)) as u16,
            block_light: dequantize_light((w0 >> BLOCK_LIGHT_SHIFT) & LIGHT_MASK),
            sky_light: dequantize_light((w0 >> SKY_LIGHT_SHIFT) & LIGHT_MASK),
            ao: ((w2 >> AO_SHIFT) & 3) as u8,
            flags: (((w2 >> FLAGS_SHIFT) & u32::from(FLAG_MASK)) as u8) & (LEGACY_FLAG_MASK as u8),
        }
    }

    /// Returns the raw 11-bit quantized position codes `[x, y, z]`.
    pub fn pos_q(&self) -> [u16; 3] {
        [
            ((self.words[0] >> POS_X_SHIFT) & POS_MASK) as u16,
            ((self.words[0] >> POS_Y_SHIFT) & POS_MASK) as u16,
            ((self.words[1] >> POS_Z_SHIFT) & POS_MASK) as u16,
        ]
    }

    /// Returns all 14 flag bits (`0..6` legacy, `6..14` reserved).
    pub fn flags(&self) -> u16 {
        ((self.words[2] >> FLAGS_SHIFT) & u32::from(FLAG_MASK)) as u16
    }

    /// Returns the 8 reserved flag bits shifted down to `0..=255`.
    pub fn reserved_flags(&self) -> u8 {
        ((self.flags() & RESERVED_FLAG_MASK) >> LEGACY_FLAG_BITS) as u8
    }

    /// Serializes this vertex as 12 little-endian bytes.
    pub fn to_bytes(&self) -> [u8; COMPACT_VERTEX_BYTES] {
        let mut out = [0u8; COMPACT_VERTEX_BYTES];
        for (i, w) in self.words.iter().enumerate() {
            out[i * 4..i * 4 + 4].copy_from_slice(&w.to_le_bytes());
        }
        out
    }

    /// Deserializes a vertex from 12 little-endian bytes.
    pub fn from_bytes(b: &[u8; COMPACT_VERTEX_BYTES]) -> Self {
        let word = |i: usize| u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
        Self {
            words: [word(0), word(4), word(8)],
        }
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_world;
