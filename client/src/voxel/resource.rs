//! Resource-pack metadata (format v1): manifest and block looks.
//! Pure parsing; reading files and decoding images happens in the backend.
use super::glow::{self, Glow};
use crate::voxel::finishes::{CoverLook, JoinLook, PetalLook, TallLook};
use serde::Deserialize;
use std::collections::BTreeMap;
mod parse_blocks_ops;
pub use parse_blocks_ops::parse_blocks;

pub const FORMAT_VERSION: u32 = 1;
pub const TILE_SIZES: [u32; 5] = [16, 32, 64, 128, 256];

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Manifest {
    pub format_version: u32,
    pub id: String,
    pub name: String,
    pub tile_size: u32,
    /// 作者声明的资源版本；无版本的包仍可在本机使用。
    #[serde(default, deserialize_with = "read_resource_version")]
    pub version: Option<String>,
}

fn read_resource_version<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<String>, D::Error> {
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(value.as_str().map(str::to_owned))
}

pub fn parse_manifest(json: &str) -> Result<Manifest, String> {
    let m: Manifest = serde_json::from_str(json).map_err(|e| format!("pack.json：{e}"))?;
    if m.format_version > FORMAT_VERSION {
        return Err(format!(
            "材质包格式 {} 高于支持的 {FORMAT_VERSION}",
            m.format_version
        ));
    }
    if !TILE_SIZES.contains(&m.tile_size) {
        return Err(format!("tile_size {} 不在 {TILE_SIZES:?} 中", m.tile_size));
    }
    Ok(m)
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Tint {
    Grass,
    Foliage,
    Water,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Render {
    #[default]
    Opaque,
    Cutout,
    Translucent,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(untagged)]
enum FaceSpec {
    Name(String),
    Detail(FaceLook),
}

/// How one face looks: a base texture, an optional overlay, optional tints.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct FaceLook {
    pub texture: String,
    pub overlay: Option<String>,
    pub tint: Option<Tint>,
    pub overlay_tint: Option<Tint>,
}

#[derive(Deserialize)]
struct RawBlock {
    #[serde(default)]
    faces: BTreeMap<String, FaceSpec>,
    #[serde(default)]
    render: Render,
    core: Option<String>,
    /// 2x2-block leaf clump drawn near the player on exposed leaves.
    bushy: Option<FaceLook>,
    cover: Option<CoverLook>,
    /// Two-block sheet of a `cross` plant.
    tall: Option<TallLook>,
    /// Tilted petals drawn near the player on `cross` flowers.
    petals: Option<PetalLook>,
    #[serde(default)]
    joins_slope: bool,
    joins: Option<JoinLook>,
    /// Single texture of `cross` blocks (plants, torches).
    texture: Option<String>,
    #[serde(default)]
    model: String,
    light: Option<serde_json::Value>,
    arm: Option<String>,
    parts: Option<serde_json::Value>,
    #[serde(flatten)]
    glow: glow::RawGlow,
}

#[derive(Deserialize)]
struct RawBlocks {
    blocks: BTreeMap<String, RawBlock>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BlockLook {
    pub render: Render,
    faces: BTreeMap<String, FaceLook>,
    core: Option<String>,
    /// Leaf clump texture, see the pack format's `bushy`.
    pub bushy: Option<FaceLook>,
    /// Render-only grass on top of the block, see the pack format's `cover`.
    pub cover: Option<CoverLook>,
    /// Sheet of a plant drawn two blocks high, see the pack format's `tall`.
    pub tall: Option<TallLook>,
    pub petals: Option<PetalLook>,
    /// Sides turn into the top texture where the next block down the slope
    /// also has this set.
    pub joins_slope: bool,
    pub joins: Option<JoinLook>,
    pub glow: Glow,
    /// Textures used by the block's multi-box model besides its faces.
    pub model_textures: Vec<String>,
}

/// Names of the six faces in [`crate::voxel::vertex::NORMALS`] order.
const FACE_KEYS: [&str; 6] = ["east", "west", "up", "down", "south", "north"];

impl BlockLook {
    /// The look behind a sheet name made by [`crate::voxel::models::Models::add_finishes`],
    /// with its prefix (`bushy:`, `cover:`, `high:` or `tall:`).
    pub fn sheet(&self, prefix: &str) -> Option<&FaceLook> {
        use crate::voxel::finishes::{BUSHY_PREFIX, COVER_PREFIX, HIGH_PREFIX, TALL_PREFIX};
        match prefix {
            BUSHY_PREFIX => self.bushy.as_ref(),
            COVER_PREFIX => self.cover.as_ref().map(|c| &c.look),
            HIGH_PREFIX => self.cover.as_ref()?.high.as_ref(),
            TALL_PREFIX => self.tall.as_ref().map(|t| &t.look),
            _ => None,
        }
    }

    /// Whether the block has any sheet covering 2x2 blocks.
    pub fn has_sheet(&self) -> bool {
        self.bushy.is_some() || self.cover.is_some() || self.tall.is_some()
    }

    /// Look of face `face` (index into `NORMALS`). Specific face wins over
    /// `front` (south, +Z: the face a `Faced` block reserves a slot for) over `side` (horizontal faces) over `all`.
    /// Connector blocks show their core texture on every face, and `cross`
    /// blocks their single texture.
    pub fn face(&self, face: usize) -> Option<FaceLook> {
        let horizontal = !(2..4).contains(&face);
        let keys = [
            Some(FACE_KEYS[face]),
            (face == 4).then_some("front"),
            horizontal.then_some("side"),
            Some("all"),
        ];
        keys.into_iter()
            .flatten()
            .find_map(|k| self.faces.get(k).cloned())
            .or_else(|| {
                self.core.as_ref().map(|t| FaceLook {
                    texture: t.clone(),
                    overlay: None,
                    tint: None,
                    overlay_tint: None,
                })
            })
    }
}

#[cfg(test)]
mod tests;
