//! 超分对比：实验页里三项单选（A模型、通用、自研），都固定在 50% 渲染比例，好同条件比。
//! 游戏里按 F3+Y 在三项之间当场切换，屏幕下方常驻一行写着现在用的算法和显卡耗时。
//!
//! A模型装不上或中途出错时引擎自动退回原来的超分，这一行写明原因。

use mw_graphics::{Quality, Renderer, UpscaleMethod, Upscaler, UpscalerFactory};
use mw_lab::Session;
use mw_lab_neural::{Neural, Weights};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::Arc;

/// 三项的实验编号，顺序即切换顺序。
pub const IDS: [&str; 3] = ["upscale-ai", "upscale-general", "upscale-own"];
const NAMES: [&str; 3] = ["A模型", "通用超分", "自研超分"];
/// 现在选中第几项加一；0 为都没开。
static MODE: AtomicU8 = AtomicU8::new(0);

fn mode() -> Option<usize> {
    usize::from(MODE.load(Ordering::Relaxed)).checked_sub(1)
}

/// 程序旁边有权重文件就用它，没有或读不了就用编进程序的那份。
fn weights() -> Result<Weights, String> {
    let beside = std::env::current_exe()
        .ok()
        .and_then(|exe| Some(exe.parent()?.join("models/recon.mwnn")));
    if let Some(path) = beside.filter(|p| p.is_file()) {
        let bytes = std::fs::read(&path).map_err(|e| format!("{}：{e}", path.display()))?;
        return Weights::parse(&bytes);
    }
    Weights::parse(mw_lab_neural::BUILTIN)
}

fn factory() -> UpscalerFactory {
    Arc::new(|device, queue, linear| {
        let made = Neural::new(device, queue, &weights()?, linear)?;
        Ok(Box::new(made) as Box<dyn Upscaler>)
    })
}

/// 按开关装上或撤掉。开关变了、光影档位换了都要调。
pub(super) fn sync(session: &Session, gpu: &mut Renderer) {
    let now = IDS.iter().position(|id| session.active(id));
    let was = mode();
    MODE.store(now.map_or(0, |i| i as u8 + 1), Ordering::Relaxed);
    if now == Some(0) {
        gpu.set_upscaler(Some(factory()));
    } else if was == Some(0) {
        gpu.set_upscaler(None);
    }
}

/// 对比开着时改掉玩家的画质：固定 50% 渲染、开时域超分，算法按选的项。
pub fn quality(mut quality: Quality) -> Quality {
    if let Some(at) = mode() {
        quality.scale = 0.5;
        quality.temporal = true;
        quality.method = if at == 2 {
            UpscaleMethod::Own
        } else {
            UpscaleMethod::General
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
    if at == 0 && !gpu.external_upscaling() {
        name = match gpu.upscaler_problem() {
            Some(why) => format!("A模型用不了，已退回原超分（{why}）"),
            None => "A模型准备中".to_string(),
        };
    } else if at == 1 && gpu.upscale_method() == Some(UpscaleMethod::Own) {
        name = "通用超分用不了，现在是自研超分".to_string();
    }
    let pass = gpu.gpu_passes().iter().find(|p| p.name == "upscale");
    let time = match (pass, gpu.gpu_ms()) {
        (Some(p), Some(total)) => format!("超分 {:.2} 毫秒，整帧 {total:.2} 毫秒", p.ms),
        _ => "显卡耗时未知".to_string(),
    };
    Some(format!("超分：{name} · {time} · F3+Y 切换"))
}
