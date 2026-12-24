//! 从 `resource` 拆出：`parse_blocks`。

use super::*;

pub fn parse_blocks(json: &str) -> Result<BTreeMap<String, BlockLook>, String> {
    let raw: RawBlocks = serde_json::from_str(json).map_err(|e| format!("blocks.json：{e}"))?;
    Ok(raw
        .blocks
        .into_iter()
        .map(|(name, b)| {
            let plant = b.bushy.is_some() || (b.model == "cross" && b.light.is_none());
            let glow = Glow::new(&b.glow, plant, b.light.is_some(), b.cover.is_some());
            let model_textures = glow::model_textures(b.arm, b.parts.as_ref());
            let faces = b
                .faces
                .into_iter()
                .map(|(k, v)| {
                    let look = match v {
                        FaceSpec::Name(texture) => FaceLook {
                            texture,
                            overlay: None,
                            tint: None,
                            overlay_tint: None,
                        },
                        FaceSpec::Detail(d) => d,
                    };
                    (k, look)
                })
                .collect();
            (
                name,
                BlockLook {
                    render: b.render,
                    faces,
                    core: b.core.or(b.texture),
                    bushy: b.bushy,
                    cover: b.cover,
                    tall: b.tall,
                    petals: b.petals,
                    joins_slope: b.joins_slope,
                    joins: b.joins,
                    glow,
                    model_textures,
                },
            )
        })
        .collect())
}
