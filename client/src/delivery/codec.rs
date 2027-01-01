//! 回放按小端 20 字节顶点和 u32 索引写十六进制串，避免依赖内存布局。
use crate::voxel::{lamps::Lamp, vertex::VERTEX_BYTES, ChunkMesh, ChunkVertex, MeshPart};
use serde::{de::Error, Deserialize, Deserializer, Serialize, Serializer};

fn hex(bytes: impl Iterator<Item = u8>) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut result = String::with_capacity(bytes.size_hint().0 * 2);
    for b in bytes {
        result.push(DIGITS[(b >> 4) as usize] as char);
        result.push(DIGITS[(b & 15) as usize] as char);
    }
    result
}

fn decode(s: &str) -> Result<Vec<u8>, &'static str> {
    if s.len() % 2 != 0 {
        return Err("partial byte");
    }
    let digit = |b| match b {
        b'0'..=b'9' => Ok(b - b'0'),
        b'a'..=b'f' => Ok(b - b'a' + 10),
        _ => Err("bad hex"),
    };
    s.as_bytes()
        .chunks_exact(2)
        .map(|p| Ok(digit(p[0])? << 4 | digit(p[1])?))
        .collect()
}

pub mod bytes {
    use super::*;
    pub fn serialize<S: Serializer>(data: &[u8], s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&hex(data.iter().copied()))
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<u8>, D::Error> {
        decode(&String::deserialize(d)?).map_err(D::Error::custom)
    }
}
pub mod layers {
    use super::*;
    pub fn serialize<S: Serializer>(data: &[Vec<u8>], s: S) -> Result<S::Ok, S::Error> {
        s.collect_seq(data.iter().map(|l| hex(l.iter().copied())))
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<Vec<u8>>, D::Error> {
        Vec::<String>::deserialize(d)?
            .iter()
            .map(|s| decode(s).map_err(D::Error::custom))
            .collect()
    }
}

#[derive(Serialize, Deserialize)]
struct Part {
    vertices: String,
    indices: String,
}

impl Part {
    fn pack(part: &MeshPart) -> Self {
        Self {
            vertices: hex(part.vertices.iter().flat_map(ChunkVertex::to_bytes)),
            indices: hex(part.indices.iter().flat_map(|i| i.to_le_bytes())),
        }
    }
    fn unpack(self) -> Result<MeshPart, &'static str> {
        let v = decode(&self.vertices)?;
        let i = decode(&self.indices)?;
        if v.len() % VERTEX_BYTES != 0 || i.len() % 4 != 0 {
            return Err("partial mesh");
        }
        let part = MeshPart {
            vertices: v
                .chunks_exact(VERTEX_BYTES)
                .map(|b| ChunkVertex::from_bytes(b.try_into().unwrap()))
                .collect(),
            indices: i
                .chunks_exact(4)
                .map(|b| u32::from_le_bytes(b.try_into().unwrap()))
                .collect(),
        };
        if !part.is_valid()
            || part
                .vertices
                .iter()
                .any(|v| v.pos.iter().any(|v| !v.is_finite()))
        {
            return Err("invalid triangles");
        }
        Ok(part)
    }
}

#[derive(Serialize, Deserialize)]
struct Mesh<L> {
    key: [i64; 3],
    revision: u64,
    opaque: Part,
    translucent: Part,
    lamps: L,
}

pub mod meshes {
    use super::*;
    pub fn serialize<S: Serializer>(data: &[ChunkMesh], s: S) -> Result<S::Ok, S::Error> {
        s.collect_seq(data.iter().map(|m| Mesh {
            key: m.key,
            revision: m.revision,
            lamps: &m.lamps,
            opaque: Part::pack(&m.opaque),
            translucent: Part::pack(&m.translucent),
        }))
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<ChunkMesh>, D::Error> {
        Vec::<Mesh<Vec<Lamp>>>::deserialize(d)?
            .into_iter()
            .map(|m| {
                Ok(ChunkMesh {
                    key: m.key,
                    revision: m.revision,
                    lamps: m.lamps,
                    opaque: m.opaque.unpack().map_err(D::Error::custom)?,
                    translucent: m.translucent.unpack().map_err(D::Error::custom)?,
                })
            })
            .collect()
    }
}
