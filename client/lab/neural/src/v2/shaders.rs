//! 拼接 V2 各计算管线的 WGSL 源码，并复用 `mw_graphics::shader_check::validate` 校验。

use crate::v2::layout::{Conv1x1, GatedBlock, HEAD_LOCAL_BASE};

const COMMON: &str = include_str!("shaders/common.wgsl");

pub fn dilate() -> String {
    include_str!("shaders/dilate.wgsl").to_string()
}

pub fn stem(layer: &Conv1x1, correct: bool) -> String {
    let general_decl = if correct {
        "@group(0) @binding(10) var general: texture_2d<f32>;"
    } else {
        ""
    };
    let fill_general = if correct {
        "for (var s = 0u; s < 4u; s++) {\n\
             let out_p = rp * 2u + vec2(s % 2u, s / 2u);\n\
             let gcol = (shown(textureLoad(general, out_p, 0).rgb) - center) * 4.;\n\
             x[21u + s] += gcol.r * 0.25;\n\
             x[25u + s] += gcol.g * 0.25;\n\
             x[29u + s] += gcol.b * 0.25;\n\
         }"
    } else {
        ""
    };
    let base_ch = if correct { 33u32 } else { 21u32 };
    let body = include_str!("shaders/stem.wgsl").replace("FILL_GENERAL", fill_general);
    format!(
        "const OUT: u32 = {}u;\nconst IN_GROUPS: u32 = {}u;\nconst BASE_CH: u32 = {base_ch}u;\n{COMMON}\n{general_decl}\n{body}",
        layer.outputs / 4,
        layer.inputs / 4
    )
}

pub fn gated_res(block: &GatedBlock) -> String {
    format!(
        "const GROUPS: u32 = {}u;\nconst DILATION: u32 = {}u;\n{}",
        block.channels / 4,
        block.dilation,
        include_str!("shaders/gated_res.wgsl")
    )
}

pub fn conv1x1(layer: &Conv1x1, split: usize) -> String {
    let (first, second) = (split / 4, (layer.inputs - split) / 4);
    format!(
        "const IN0: u32 = {first}u;\nconst IN1: u32 = {second}u;\nconst OUT: u32 = {}u;\n{}",
        layer.outputs / 4,
        include_str!("shaders/conv1x1.wgsl")
    )
}

pub fn pool(channels: usize) -> String {
    format!(
        "const GROUPS: u32 = {}u;\n{}",
        channels / 4,
        include_str!("../shaders/pool.wgsl")
    )
}

pub fn latent(feat_channels: usize) -> String {
    format!(
        "const FEAT_GROUPS: u32 = {}u;\n{}",
        feat_channels / 4,
        include_str!("shaders/latent.wgsl")
    )
}

pub fn compose(feat_channels: usize, correct: bool) -> String {
    let out_head = if correct { 12u32 } else { 11u32 };
    let head_in = feat_channels + HEAD_LOCAL_BASE + if correct { 12 } else { 0 };
    let head_in_groups = head_in.next_multiple_of(4) / 4;
    let general_decl = if correct {
        "@group(0) @binding(11) var general: texture_2d<f32>;"
    } else {
        ""
    };
    // 特征和最终混合使用同一组通用超分颜色，只采样和映射一次。
    let fill_head_general = if correct {
        "var candidates: array<vec3<f32>, 4>;\n\
         for (var s = 0u; s < 4u; s++) {\n\
             let out_p = id.xy * 2u + vec2(s % 2u, s / 2u);\n\
             candidates[s] = shown(textureLoad(general, out_p, 0).rgb);\n\
             let gcol = (candidates[s] - center) * 4.;\n\
             hin[off + 15u + s] = gcol.r;\n\
             hin[off + 19u + s] = gcol.g;\n\
             hin[off + 23u + s] = gcol.b;\n\
         }"
    } else {
        ""
    };
    let blend = if correct {
        "var mixes = vec3(head[9u][s], head[10u][s], head[11u][s]);\n\
         if frame.reset != 0u { mixes.x -= 20.; }\n\
         mixes = exp(mixes - max(mixes.x, max(mixes.y, mixes.z)));\n\
         mixes /= mixes.x + mixes.y + mixes.z;\n\
         y = past * mixes.x + current * mixes.y + candidates[s] * mixes.z;"
    } else {
        "var mixes = vec2(head[9u][s], head[10u][s]);\n\
         if frame.reset != 0u { mixes.x -= 20.; }\n\
         mixes = exp(mixes - max(mixes.x, mixes.y));\n\
         mixes /= mixes.x + mixes.y;\n\
         y = past * mixes.x + current * mixes.y;"
    };
    let body = include_str!("shaders/compose.wgsl")
        .replace("FILL_HEAD_GENERAL", fill_head_general)
        .replace("COMPOSE_BLEND", blend);
    format!(
        "const FEAT_GROUPS: u32 = {}u;\nconst HEAD_IN_GROUPS: u32 = {head_in_groups}u;\n\
         const OUT_HEAD: u32 = {out_head}u;\n{COMMON}\n{general_decl}\n{body}",
        feat_channels / 4
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_v2_shader_validates() {
        for correct in [false, true] {
            for [b, c] in [[24, 32], [16, 24]] {
                let inp: usize = 21 + if correct { 12 } else { 0 } + 8;
                let s = Conv1x1 {
                    inputs: inp.next_multiple_of(4),
                    outputs: b,
                    data: Vec::new(),
                };
                let p = Conv1x1 {
                    inputs: b,
                    outputs: c,
                    data: Vec::new(),
                };
                let m = Conv1x1 {
                    inputs: b + c,
                    outputs: b,
                    data: Vec::new(),
                };
                let g1 = GatedBlock {
                    channels: b,
                    dilation: 1,
                    data: Vec::new(),
                };
                let g2 = GatedBlock {
                    channels: c,
                    dilation: 2,
                    data: Vec::new(),
                };
                for (idx, src) in [
                    dilate(),
                    stem(&s, correct),
                    gated_res(&g1),
                    gated_res(&g2),
                    conv1x1(&p, b),
                    conv1x1(&m, b),
                    pool(b),
                    latent(b),
                    compose(b, correct),
                ]
                .into_iter()
                .enumerate()
                {
                    if let Err(e) = mw_graphics::shader_check::validate(&src) {
                        panic!("correct={correct} [{b},{c}] shader {idx}: {e}");
                    }
                }
            }
        }
    }
}
