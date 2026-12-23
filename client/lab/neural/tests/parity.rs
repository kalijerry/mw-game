//! 显卡推理和训练代码对同一段画面的核对。要本机先导出样本和期望值，所以默认忽略：
//! `MW_NEURAL_CLIP=段目录 MW_NEURAL_EXPECT=期望目录 cargo test -p mw-lab-neural --test parity -- --ignored --nocapture`
//! 段目录是离线采集器写出的一段序列；期望目录逐帧放 `0000.f32`……，内容是显示值的 RGB 单精度。
//! `MW_NEURAL_WEIGHTS` 可换权重文件，缺省用编进程序的那份。

use mw_lab_neural::{Neural, Weights, BUILTIN};
use std::path::{Path, PathBuf};

mod rig;

fn floats(file: &Path) -> Vec<f32> {
    let bytes = std::fs::read(file).unwrap();
    bytes
        .chunks_exact(4)
        .map(|b| f32::from_le_bytes(b.try_into().unwrap()))
        .collect()
}

#[test]
#[ignore = "要本机样本和期望值"]
fn matches_the_training_code() {
    let env = |k: &str| PathBuf::from(std::env::var_os(k).unwrap_or_else(|| panic!("缺 {k}")));
    let (clip, expect) = (env("MW_NEURAL_CLIP"), env("MW_NEURAL_EXPECT"));
    let bytes = match std::env::var_os("MW_NEURAL_WEIGHTS") {
        Some(path) => std::fs::read(path).unwrap(),
        None => BUILTIN.to_vec(),
    };
    let weights = Weights::parse(&bytes).unwrap();
    let meta: serde_json::Value =
        serde_json::from_slice(&std::fs::read(clip.join("manifest.json")).unwrap()).unwrap();
    let rig = rig::Rig::new(&meta);
    let mut net = Neural::new(&rig.device, &rig.queue, &weights, true).unwrap();
    rig.resize(&mut net);
    let mut worst = 0f64;
    let frames = meta["frames"].as_array().unwrap();
    for (i, frame) in frames.iter().enumerate() {
        let file = expect.join(format!("{i:04}.f32"));
        if !file.is_file() {
            break;
        }
        let got = rig.run(&mut net, &clip.join(format!("{i:04}")), frame);
        let want = floats(&file);
        assert_eq!(got.len(), want.len());
        let mut sum = 0.;
        let mut far = 0usize;
        for (a, b) in got.iter().zip(&want) {
            let d = f64::from((a - b).abs());
            sum += d;
            far += usize::from(d > 0.02);
        }
        let mean = sum / want.len() as f64;
        let share = far as f64 / want.len() as f64;
        println!("帧 {i}：平均绝对差 {mean:.6}，超过 0.02 的占 {share:.6}");
        worst = worst.max(mean);
    }
    let error = pollster::block_on(rig.scope_error());
    assert!(error.is_none(), "{error:?}");
    assert!(worst < 0.002, "和训练代码差得太多：{worst}");
}
