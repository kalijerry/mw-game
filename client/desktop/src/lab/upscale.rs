//! 超分对比：实验页里五项单选（修正网络 V2、修正网络 V1、通用、自研、A模型），都固定在 50% 渲染比例，好同条件比。
//! 游戏里按 F3+Y 在五项之间当场切换，屏幕下方常驻一行写着现在用的算法和显卡耗时。
//!
//! 网络装不上或中途出错时引擎自动退回别的超分，这一行写明原因。

use mw_graphics::{Quality, Renderer, UpscaleMethod};
use mw_lab::Session;
use mw_ui::settings::NeuralModel;
use std::sync::atomic::{AtomicU8, Ordering};

/// 五项的实验编号，顺序即切换顺序。
pub const IDS: [&str; 5] = [
    "upscale-correct-v2",
    "upscale-correct",
    "upscale-general",
    "upscale-own",
    "upscale-a",
];
const NAMES: [&str; 5] = [
    "修正网络 V2",
    "修正网络 V1",
    "通用超分",
    "自研超分",
    "A模型",
];
/// 现在选中第几项加一；0 为都没开。
static MODE: AtomicU8 = AtomicU8::new(0);

fn mode() -> Option<usize> {
    usize::from(MODE.load(Ordering::Relaxed)).checked_sub(1)
}

/// 当前是否打开了任意一项实验超分对比。
pub fn active() -> bool {
    mode().is_some()
}

/// 当前实验超分对比选中的神经模型；未选修正网络时返回 `None`。
pub fn neural_model() -> Option<NeuralModel> {
    match mode()? {
        0 => Some(NeuralModel::V2),
        1 => Some(NeuralModel::V1),
        _ => None,
    }
}

/// 按开关装上或撤掉。开关变了、光影档位换了都要调。
pub(super) fn sync(session: &Session, gpu: &mut Renderer) {
    let now = IDS.iter().position(|id| session.active(id));
    let was_model = neural_model();
    MODE.store(now.map_or(0, |i| i as u8 + 1), Ordering::Relaxed);
    if let Some(model) = neural_model() {
        gpu.set_upscaler(Some(crate::neural_upscale::factory(model)));
    } else if was_model.is_some() {
        gpu.set_upscaler(None);
    }
}

/// 对比开着时改掉玩家的画质：固定 50% 渲染、开时域超分，算法按选的项。
pub fn quality(mut quality: Quality) -> Quality {
    if let Some(at) = mode() {
        quality.scale = 0.5;
        quality.temporal = true;
        // 训练时的通用结果不带锐化，几项都关掉才好比。
        quality.sharpness = 0.;
        quality.method = match at {
            3 => UpscaleMethod::Own,
            4 => UpscaleMethod::Ai,
            _ => UpscaleMethod::General,
        };
    }
    quality
}

/// 网络和对比都要线性亮度的画面：高档得开着光晕才是，对比开着时一并打开，不改玩家存的设置。
pub fn glow(wanted: bool) -> bool {
    wanted || mode().is_some()
}

/// 下一项是哪个；对比没开时返回 `None`。
pub(super) fn next() -> Option<&'static str> {
    mode().map(|at| IDS[(at + 1) % IDS.len()])
}

/// 屏幕下方常驻的一行。
pub fn line(gpu: &Renderer) -> Option<String> {
    let at = mode()?;
    let mut name = NAMES[at].to_string();
    let used = gpu.upscale_method();
    if matches!(at, 0 | 1) && !gpu.external_upscaling() {
        name = match gpu.upscaler_problem() {
            Some(why) => format!("{}不可用，现在是原超分（{why}）", NAMES[at]),
            None => format!("{}准备中", NAMES[at]),
        };
    } else if at == 2 && used == Some(UpscaleMethod::Own) {
        name = "通用超分用不了，现在是自研超分".to_string();
    } else if at == 4 && used != Some(UpscaleMethod::Ai) {
        name = "A模型没在用（准备中或已回退）".to_string();
    }
    let pass = gpu.gpu_passes().iter().find(|p| p.name == "upscale");
    let time = match (pass, gpu.gpu_ms()) {
        (Some(p), Some(total)) => format!("超分这一步 {:.2} 毫秒，整帧 {total:.2} 毫秒", p.ms),
        _ => "显卡耗时未知".to_string(),
    };
    Some(format!("超分：{name} · {time} · F3+Y 切换"))
}
