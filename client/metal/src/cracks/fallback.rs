//! 挖掘裂纹 10 阶段内置退路贴图生成（`16×16` RGBA），确保未载入材质包贴图时裂纹仍可见。

use mw_scene::scene::crack::CRACK_STAGES;

/// 内置裂纹退路贴图边长。
pub(crate) const FALLBACK_SIZE: u32 = 16;

/// 生成 `CRACK_STAGES`（10）张渐进裂纹 `16×16` RGBA 图像。
pub(crate) fn fallback_crack_layers() -> Vec<Vec<u8>> {
    let side = FALLBACK_SIZE as usize;
    let mut out = Vec::with_capacity(CRACK_STAGES);
    for stage in 0..CRACK_STAGES {
        let mut px = vec![0u8; side * side * 4];
        let progress = (stage + 1) as f32 / CRACK_STAGES as f32;
        let reach = 2.0 + progress * 7.5;
        let branches = 3 + stage / 2;
        for b in 0..branches {
            let angle = (b as f32) * 2.39996 + (stage as f32) * 0.17;
            let dx = angle.cos();
            let dy = angle.sin();
            let steps = (reach * 2.0) as usize;
            for s in 0..=steps {
                let t = s as f32 * 0.5;
                let jitter = ((s as f32 * 1.9 + b as f32 * 3.1).sin()) * 0.65;
                let x = (7.5 + dx * t - dy * jitter).round() as isize;
                let y = (7.5 + dy * t + dx * jitter).round() as isize;
                if (0..side as isize).contains(&x) && (0..side as isize).contains(&y) {
                    let idx = (y as usize * side + x as usize) * 4;
                    let alpha = (110.0 + progress * 125.0).min(240.0) as u8;
                    px[idx] = 18;
                    px[idx + 1] = 16;
                    px[idx + 2] = 14;
                    px[idx + 3] = px[idx + 3].max(alpha);
                }
            }
        }
        out.push(px);
    }
    out
}
