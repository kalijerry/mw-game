//! V2 WGSL 推理与 Python 参考实现的数值对齐测试。
//! 运行：`MW_NEURAL_V2_CLIP=目录 cargo test --manifest-path client/Cargo.toml -p mw-lab-neural --test parity_v2 -- --ignored --nocapture`

use mw_lab_neural::Weights;
use serde_json::Value;
use std::path::{Path, PathBuf};

mod gpu;

fn floats(path: &Path) -> Vec<f32> {
    std::fs::read(path)
        .unwrap()
        .chunks_exact(4)
        .map(|b| f32::from_le_bytes(b.try_into().unwrap()))
        .collect()
}

#[test]
#[ignore = "需要 parity_v2.py 生成样本"]
fn v2_matches_python() {
    let clip = PathBuf::from(std::env::var_os("MW_NEURAL_V2_CLIP").expect("缺 MW_NEURAL_V2_CLIP"));
    let meta: Value =
        serde_json::from_slice(&std::fs::read(clip.join("manifest.json")).unwrap()).unwrap();
    let weights = Weights::parse(&std::fs::read(clip.join("model.mwnn")).unwrap()).unwrap();
    let render = [
        meta["render"][0].as_u64().unwrap() as u32,
        meta["render"][1].as_u64().unwrap() as u32,
    ];
    let correct = meta["route"].as_str().unwrap() == "correct";
    let harness = gpu::Harness::new(render);
    let mut net = harness.build(&weights, correct, render);
    let mut worst = 0f64;
    for (i, frame) in meta["frames"].as_array().unwrap().iter().enumerate() {
        let dir = clip.join(format!("{i:04}"));
        let got = harness.run(&mut net, &dir, &meta, frame);
        let want = floats(&dir.join("expect.f32"));
        let mae = got
            .iter()
            .zip(&want)
            .map(|(a, b)| f64::from((a - b).abs()))
            .sum::<f64>()
            / want.len() as f64;
        let over = got
            .iter()
            .zip(&want)
            .filter(|(a, b)| (*a - *b).abs() > 0.02)
            .count() as f64
            / want.len() as f64;
        println!(
            "V2 ({}/{}) 帧 {i}：MAE={mae:.6}，>0.02={over:.6}",
            meta["route"], meta["tier"]
        );
        worst = worst.max(mae);
    }
    assert!(harness.validation_error().is_none(), "WGSL 验证错误");
    assert!(worst < 0.002, "V2 与 Python 偏差过大：{worst}");
}
