//! Geometry format abstraction and default 20-byte / prototype 12-byte backends.

use super::{CompactError, CompactVertex, COMPACT_VERTEX_BYTES};
use crate::voxel::vertex::{pack, ChunkVertex, VERTEX_BYTES};

/// Geometry encoding backend abstraction.
///
/// Preserves the existing 20-byte [`ChunkVertex`] wire layout as [`DefaultGeometryFormat`]
/// while allowing compact formats to be tested and swapped behind one interface.
pub trait GeometryFormat {
    /// Encoded size of one vertex in bytes.
    const VERTEX_BYTES: usize;
    /// Stable format identifier.
    const NAME: &'static str;
    /// Whether round-tripping through this format preserves every field bit-for-bit.
    const LOSSLESS: bool;

    /// Encodes a slice of [`ChunkVertex`] values to little-endian bytes.
    fn encode_slice(vertices: &[ChunkVertex]) -> Result<Vec<u8>, CompactError>;
    /// Decodes bytes written by [`Self::encode_slice`].
    fn decode_slice(bytes: &[u8]) -> Result<Vec<ChunkVertex>, CompactError>;
}

/// Default fallback backend keeping the exact 20-byte [`ChunkVertex`] contract.
pub struct LegacyVertexFormat;

impl GeometryFormat for LegacyVertexFormat {
    const VERTEX_BYTES: usize = VERTEX_BYTES;
    const NAME: &'static str = "legacy-20b";
    const LOSSLESS: bool = true;

    fn encode_slice(vertices: &[ChunkVertex]) -> Result<Vec<u8>, CompactError> {
        Ok(pack(vertices))
    }

    fn decode_slice(bytes: &[u8]) -> Result<Vec<ChunkVertex>, CompactError> {
        if bytes.len() % Self::VERTEX_BYTES != 0 {
            return Err(CompactError::BadByteLength {
                got: bytes.len(),
                stride: Self::VERTEX_BYTES,
            });
        }
        Ok(bytes
            .chunks_exact(Self::VERTEX_BYTES)
            .map(|c| ChunkVertex::from_bytes(c.try_into().expect("20 bytes")))
            .collect())
    }
}

/// Prototype 12-byte (96-bit) compact backend backed by [`CompactVertex`].
pub struct CompactVertexFormat;

impl GeometryFormat for CompactVertexFormat {
    const VERTEX_BYTES: usize = COMPACT_VERTEX_BYTES;
    const NAME: &'static str = "compact-12b";
    const LOSSLESS: bool = false;

    fn encode_slice(vertices: &[ChunkVertex]) -> Result<Vec<u8>, CompactError> {
        let mut out = Vec::with_capacity(vertices.len() * Self::VERTEX_BYTES);
        for v in vertices {
            out.extend_from_slice(&CompactVertex::try_encode(v)?.to_bytes());
        }
        Ok(out)
    }

    fn decode_slice(bytes: &[u8]) -> Result<Vec<ChunkVertex>, CompactError> {
        if bytes.len() % Self::VERTEX_BYTES != 0 {
            return Err(CompactError::BadByteLength {
                got: bytes.len(),
                stride: Self::VERTEX_BYTES,
            });
        }
        Ok(bytes
            .chunks_exact(Self::VERTEX_BYTES)
            .map(|c| CompactVertex::from_bytes(c.try_into().expect("12 bytes")).decode())
            .collect())
    }
}

/// Default geometry format alias kept on the existing 20-byte contract.
pub type DefaultGeometryFormat = LegacyVertexFormat;
