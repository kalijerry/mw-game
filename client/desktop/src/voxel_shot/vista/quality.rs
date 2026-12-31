//! 景观截图的算法选择。AI 的对照图要逐帧核对，不能把回退画面当成模型输出。

use mw_graphics::{Quality, Renderer, UpscaleMethod};
use mw_scene::scene::Frame;
use std::{fs, path::Path};

/// `MW_UPSCALE` 里的一项：算法名加每边的百分比。
pub(super) fn quality(text: &str) -> Result<Quality, String> {
    parse(text, std::env::var_os("MW_FRAMEGEN").is_some())
}

fn parse(text: &str, generate: bool) -> Result<Quality, String> {
    let mut parts = text.splitn(2, ':');
    let (method, default) = match parts.next().unwrap_or_default() {
        "own" => (UpscaleMethod::Own, "100"),
        "general" => (UpscaleMethod::General, "100"),
        "ai" => (UpscaleMethod::Ai, "50"),
        "xess" => (UpscaleMethod::XessSr, "50"),
        "nss" => (UpscaleMethod::Nss, "50"),
        name => {
            return Err(format!(
                "MW_UPSCALE 的算法应为 own、general、xess、nss 或 ai：{name}"
            ))
        }
    };
    let percent: f32 = parts
        .next()
        .unwrap_or(default)
        .parse()
        .map_err(|_| "MW_UPSCALE 的比例要是数字")?;
    if matches!(method, UpscaleMethod::Nss | UpscaleMethod::XessSr)
        && !(50.0..=100.0).contains(&percent)
    {
        return Err("外置算法截图比例限 50% 到 100%".into());
    }
    if method == UpscaleMethod::Ai {
        if percent != 50. {
            return Err("AI 超分只支持 50% 的渲染比例，请用 MW_UPSCALE=ai:50".into());
        }
        if generate {
            return Err("AI 超分不支持插帧，请取消 MW_FRAMEGEN".into());
        }
    }
    Ok(Quality {
        scale: percent / 100.,
        temporal: true,
        sharpness: 0.,
        method,
    })
}

pub(super) fn device_method(request: &str) -> Result<UpscaleMethod, String> {
    let mut device = UpscaleMethod::General;
    for text in request.split(',') {
        let method = quality(text)?.method;
        if matches!(method, UpscaleMethod::XessSr | UpscaleMethod::Nss) {
            if device != UpscaleMethod::General && method != device {
                return Err("两种外置超分需要不同的图形设备，请分开拍摄".into());
            }
            device = method;
        }
    }
    Ok(device)
}

/// 同一组截图共用的画质和尺寸，静态、走动和连续拍摄走同一套检查。
#[derive(Clone, Copy)]
pub(super) struct Shot {
    size: [u32; 2],
    pub temporal: bool,
    require: Option<UpscaleMethod>,
}

impl Shot {
    pub fn new(gpu: &mut Renderer, size: [u32; 2], quality: Quality) -> Self {
        gpu.set_quality(quality);
        Self {
            size,
            temporal: quality.temporal,
            require: matches!(
                quality.method,
                UpscaleMethod::Ai | UpscaleMethod::XessSr | UpscaleMethod::Nss
            )
            .then_some(quality.method),
        }
    }

    pub fn render(self, gpu: &mut Renderer, frame: &Frame<'_>, save: &Path) -> Result<(), String> {
        crate::far_view::prepare(frame, self.size, true);
        let ctx = egui::Context::default();
        let points = egui::vec2(self.size[0] as f32, self.size[1] as f32);
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, points)),
            ..Default::default()
        };
        let full = ctx.run_ui(raw, |_| {});
        let draw = |gpu: &mut Renderer, file: &Path| {
            gpu.draw(frame, &ctx, full, Some(file))?;
            if std::env::var_os("MW_SR_REPORT").is_some() {
                let tier = gpu.voxels().map(|(v, _)| v.tier());
                eprintln!(
                    "SR_SHOT {:?} {:?} {} {:?} {}",
                    gpu.upscale_method(),
                    gpu.render_size().0,
                    gpu.gpu_report().backend,
                    tier,
                    gpu.samples()
                );
            }
            Ok::<(), String>(())
        };
        let Some(expected) = self.require else {
            return draw(gpu, save);
        };
        checked(save, |temp| {
            draw(gpu, temp)?;
            if gpu.upscale_method() != Some(expected) || gpu.upscale_refused().is_some() {
                let reason = gpu
                    .upscale_refused()
                    .or_else(|| gpu.render_size().1)
                    .unwrap_or("当前帧没有启用目标算法");
                return Err(format!("{expected:?} 超分截图拒绝回退：{reason}"));
            }
            Ok(())
        })
    }
}

/// 离屏绘制结束后才能查到实际算法。先写同目录的临时文件，校验失败时保留原图。
fn checked(save: &Path, draw: impl FnOnce(&Path) -> Result<(), String>) -> Result<(), String> {
    let temp = save.with_extension(format!("{}.tmp", std::process::id()));
    fs::File::create_new(&temp).map_err(|e| format!("{}：{e}", temp.display()))?;
    let result = draw(&temp)
        .and_then(|()| fs::rename(&temp, save).map_err(|e| format!("{}：{e}", save.display())));
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ai_only_accepts_half_resolution_without_frame_generation() {
        let q = parse("ai", false).unwrap();
        assert_eq!(q, parse("ai:50", false).unwrap());
        assert_eq!(q.method, UpscaleMethod::Ai);
        assert_eq!((q.temporal, q.scale, q.sharpness), (true, 0.5, 0.));
        for name in ["ai:67", "ai:100", "ai:NaN", "ai:"] {
            assert!(parse(name, false).is_err());
        }
        assert!(parse("ai", true).is_err());
        assert_eq!(parse("own", true).unwrap().scale, 1.);
        assert_eq!(parse("general:67", false).unwrap().scale, 0.67);
    }

    #[test]
    fn vendor_shots_require_one_device_and_valid_scale() {
        assert_eq!(
            device_method("general:50,xess:67").unwrap(),
            UpscaleMethod::XessSr
        );
        assert_eq!(device_method("nss:50,nss:67").unwrap(), UpscaleMethod::Nss);
        for text in ["nss,xess", "nss:NaN", "xess:101", "nss:49"] {
            assert!(device_method(text).is_err());
        }
    }

    #[test]
    fn a_rejected_frame_does_not_replace_the_previous_image() {
        let dir = tempfile::tempdir().unwrap();
        let save = dir.path().join("shot.png");
        fs::write(&save, b"previous").unwrap();
        let result = checked(&save, |temp| {
            fs::write(temp, b"fallback").unwrap();
            Err("拒绝回退".into())
        });
        assert!(result.is_err());
        assert_eq!(fs::read(&save).unwrap(), b"previous");
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
        checked(&save, |temp| {
            fs::write(temp, b"ai").map_err(|e| e.to_string())
        })
        .unwrap();
        assert_eq!(fs::read(&save).unwrap(), b"ai");
    }
}
