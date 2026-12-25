//! V2 权重的布局、通道数检测、深度可分离门控块打包（P1/P2 骨干 + 逐像素输出头）。

use crate::Weights;

/// 递归紧凑时域特征状态通道数。
pub const LATENT_CHANNELS: usize = 8;
/// 逐像素输出头的局部线索基础通道数（历史差 12 + gone + reactive + motion_mag）。
pub const HEAD_LOCAL_BASE: usize = 15;
/// V2 `correct` 模式结构名。
pub const ARCH_V2_CORRECT: &str = "mw-neural-tsr-v2-correct";
/// V2 `scratch` 模式结构名（无通用超分依赖）。
pub const ARCH_V2_SCRATCH: &str = "mw-neural-tsr-v2-scratch";

/// P1/P2 两层骨干宽度 `[b, c]`。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct V2Widths(pub [usize; 2]);

/// 一层普通 1×1 卷积（输出偏置在前，随后 `[输入组][输出组]` 4×4 列主序矩阵）。
#[derive(Debug)]
pub struct Conv1x1 {
    pub inputs: usize,
    pub outputs: usize,
    pub data: Vec<f32>,
}

/// 一个门控深度可分离残差块：`DW3x3(dilation) -> PW1x1(C -> 2C)`。
#[derive(Debug)]
pub struct GatedBlock {
    pub channels: usize,
    pub dilation: u32,
    pub data: Vec<f32>,
}

/// 解析后的 V2 网络参数。
#[derive(Debug)]
pub struct V2Loaded {
    pub correct: bool,
    pub widths: V2Widths,
    pub stem: Conv1x1,
    pub enc1: Vec<GatedBlock>,
    pub enc2_proj: Conv1x1,
    pub enc2: Vec<GatedBlock>,
    pub merge2: Conv1x1,
    pub dec2: Vec<GatedBlock>,
    pub latent: Conv1x1,
    pub head: Conv1x1,
}

fn push_conv(want: &mut Vec<(String, Vec<usize>)>, name: &str, inp: usize, out: usize) {
    want.push((format!("{name}.weight"), vec![out, inp, 1, 1]));
    want.push((format!("{name}.bias"), vec![out]));
}

fn push_stage(want: &mut Vec<(String, Vec<usize>)>, prefix: &str, ch: usize, count: usize) {
    for idx in 0..count {
        let p = format!("{prefix}.{idx}");
        want.push((format!("{p}.dw.weight"), vec![ch, 1, 3, 3]));
        want.push((format!("{p}.dw.bias"), vec![ch]));
        want.push((format!("{p}.pw.weight"), vec![2 * ch, ch, 1, 1]));
        want.push((format!("{p}.pw.bias"), vec![2 * ch]));
    }
}

fn take_slice(flat: &[f32], at: &mut usize, n: usize) -> Vec<f32> {
    let start = *at;
    *at += n;
    flat[start..*at].to_vec()
}

fn take_conv(flat: &[f32], at: &mut usize, inp: usize, out: usize) -> Conv1x1 {
    let w = take_slice(flat, at, out * inp);
    let bias = take_slice(flat, at, out);
    pack_conv1x1(inp, out, &w, bias)
}

fn take_stage(
    flat: &[f32],
    at: &mut usize,
    ch: usize,
    count: usize,
    multi_scale: bool,
) -> Vec<GatedBlock> {
    (0..count)
        .map(|idx| {
            let dw_w = take_slice(flat, at, ch * 9);
            let dw_b = take_slice(flat, at, ch);
            let pw_w = take_slice(flat, at, 2 * ch * ch);
            let pw_b = take_slice(flat, at, 2 * ch);
            let dilation = if multi_scale && idx == 1 { 2 } else { 1 };
            pack_gated(ch, dilation, &dw_w, &dw_b, &pw_w, &pw_b)
        })
        .collect()
}

/// 解析 `.mwnn` 权重并打包成 WGSL 直接读取的布局。
pub fn load_v2(weights: &Weights) -> Result<V2Loaded, String> {
    let correct = match weights.arch.as_str() {
        ARCH_V2_CORRECT => true,
        ARCH_V2_SCRATCH => false,
        other => {
            return Err(format!(
                "权重是 {other} 结构，V2 只认 {ARCH_V2_CORRECT} 或 {ARCH_V2_SCRATCH}"
            ));
        }
    };
    let width = |name: &str, max: usize| match weights.shape(name) {
        Some(&[n, ..]) if n > 0 && n % 4 == 0 && n <= max => Ok(n),
        _ => Err(format!("权重里 {name} 的通道数不是 4 到 {max} 的 4 的倍数")),
    };
    let b = width("stem.weight", 24)?;
    let c = width("enc2_proj.weight", 32)?;
    let multi_scale = weights.shape("enc1.1.dw.weight").is_some();
    let enc_count = if multi_scale { 2 } else { 1 };
    let stem_in = 21 + if correct { 12 } else { 0 } + LATENT_CHANNELS;
    let head_in = b + HEAD_LOCAL_BASE + if correct { 12 } else { 0 };
    let kinds = if correct { 3 } else { 2 };
    let head_out = 36 + 4 * kinds;

    let mut want = Vec::new();
    push_conv(&mut want, "stem", stem_in, b);
    push_stage(&mut want, "enc1", b, enc_count);
    push_conv(&mut want, "enc2_proj", b, c);
    push_stage(&mut want, "enc2", c, enc_count);
    push_conv(&mut want, "merge2", b + c, b);
    push_stage(&mut want, "dec2", b, 1);
    push_conv(
        &mut want,
        "latent",
        b + LATENT_CHANNELS,
        2 * LATENT_CHANNELS,
    );
    push_conv(&mut want, "head", head_in, head_out);

    let refs: Vec<(&str, &[usize])> = want
        .iter()
        .map(|(n, s)| (n.as_str(), s.as_slice()))
        .collect();
    let flat = weights.flatten(&refs)?;
    let mut at = 0;
    Ok(V2Loaded {
        correct,
        widths: V2Widths([b, c]),
        stem: take_conv(&flat, &mut at, stem_in, b),
        enc1: take_stage(&flat, &mut at, b, enc_count, multi_scale),
        enc2_proj: take_conv(&flat, &mut at, b, c),
        enc2: take_stage(&flat, &mut at, c, enc_count, multi_scale),
        merge2: take_conv(&flat, &mut at, b + c, b),
        dec2: take_stage(&flat, &mut at, b, 1, false),
        latent: take_conv(&flat, &mut at, b + LATENT_CHANNELS, 2 * LATENT_CHANNELS),
        head: take_conv(&flat, &mut at, head_in, head_out),
    })
}

/// 打包 1×1 卷积：输出偏置在前，随后按 `[输入组][输出组]` 排成 4×4 列主序矩阵。
pub fn pack_conv1x1(inputs: usize, outputs: usize, w: &[f32], bias: Vec<f32>) -> Conv1x1 {
    let padded = inputs.next_multiple_of(4);
    let mut data = bias;
    for group in 0..padded / 4 {
        for out in 0..outputs / 4 {
            for col in 0..4 {
                for row in 0..4 {
                    let (i, o) = (group * 4 + col, out * 4 + row);
                    data.push(if i < inputs { w[o * inputs + i] } else { 0. });
                }
            }
        }
    }
    Conv1x1 {
        inputs: padded,
        outputs,
        data,
    }
}

/// 打包门控深度可分离残差块：`[dw_b, dw_w(9*groups), pw_b(2*C), pw_w(val+gate)]`。
pub fn pack_gated(
    ch: usize,
    dilation: u32,
    dw_w: &[f32],
    dw_b: &[f32],
    pw_w: &[f32],
    pw_b: &[f32],
) -> GatedBlock {
    let groups = ch / 4;
    let mut data = dw_b.to_vec();
    for tap in 0..9 {
        for g in 0..groups {
            for lane in 0..4 {
                data.push(dw_w[(g * 4 + lane) * 9 + tap]);
            }
        }
    }
    data.extend_from_slice(pw_b);
    for g in 0..groups {
        for half in 0..2 {
            for out in 0..groups {
                for col in 0..4 {
                    for row in 0..4 {
                        let i = g * 4 + col;
                        let o = half * ch + out * 4 + row;
                        data.push(pw_w[o * ch + i]);
                    }
                }
            }
        }
    }
    GatedBlock {
        channels: ch,
        dilation,
        data,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pack_conv1x1_pads_inputs_to_vec4() {
        let w: Vec<f32> = (0..4)
            .flat_map(|o| (0..2).map(move |i| (10 * o + i) as f32))
            .collect();
        let conv = pack_conv1x1(2, 4, &w, vec![0.; 4]);
        assert_eq!(conv.inputs, 4);
        assert_eq!(&conv.data[4..12], [0., 10., 20., 30., 1., 11., 21., 31.]);
        assert_eq!(&conv.data[12..], [0.; 8]);
    }

    #[test]
    fn builtin_v2_weights_load_and_fit_4k_budget() {
        let weights = Weights::parse(crate::BUILTIN_V2).expect("内置 V2 权重应可解析");
        assert_eq!(weights.arch, crate::v2::ARCH_V2_CORRECT);
        let loaded = load_v2(&weights).expect("内置 V2 权重结构应有效");
        assert!(loaded.correct);
        assert_eq!(loaded.widths, V2Widths([24, 32]));
        let report = crate::v2::estimate_v2_memory(loaded.widths, true, [1920, 1080], [3840, 2160]);
        assert!(
            report.total_bytes <= crate::v2::MAX_4K_BYTES,
            "4K 逻辑显存超预算: {} > {}",
            report.total_bytes,
            crate::v2::MAX_4K_BYTES
        );
    }
}
