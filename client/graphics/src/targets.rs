//! 场景绘制用的贴图。三种路径：直接画到窗口；按比例缩小再放大；为时域超分准备整套输入。
use crate::pipeline::{Output, DEPTH};
use wgpu::*;

/// 时域超分输入输出的颜色格式。
pub const WIDE: TextureFormat = TextureFormat::Rgba16Float;
/// 运动信息，单位是整幅画面的宽高。
pub const MOTION: TextureFormat = TextureFormat::Rg16Float;
/// 反应遮罩：值越大越不信任历史。
pub const REACTIVE: TextureFormat = TextureFormat::R8Unorm;

/// 建一张能画的贴图；`extra` 是绘制之外的用途。
pub fn texture(
    device: &Device,
    label: &str,
    size: [u32; 2],
    output: Output,
    extra: TextureUsages,
) -> Texture {
    device.create_texture(&TextureDescriptor {
        label: Some(label),
        size: Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: output.samples,
        dimension: TextureDimension::D2,
        format: output.format,
        usage: TextureUsages::RENDER_ATTACHMENT | extra,
        view_formats: &[],
    })
}

/// 只有离线工具需要把运动、反应遮罩、曝光和超分结果拷回。
pub(crate) fn readable(usage: TextureUsages) -> TextureUsages {
    if cfg!(feature = "training-capture") {
        usage | TextureUsages::COPY_SRC
    } else {
        usage
    }
}

/// 贴图和它的默认视图。
pub struct Image {
    pub texture: Texture,
    pub view: TextureView,
}

impl Image {
    fn new(device: &Device, label: &str, size: [u32; 2], output: Output) -> Self {
        Self::with(
            device,
            label,
            size,
            output,
            readable(TextureUsages::TEXTURE_BINDING),
        )
    }

    pub fn with(
        device: &Device,
        label: &str,
        size: [u32; 2],
        output: Output,
        extra: TextureUsages,
    ) -> Self {
        let texture = texture(device, label, size, output, extra);
        let view = texture.create_view(&Default::default());
        Self { texture, view }
    }
}

/// 只有时域超分才要的贴图。
pub struct TemporalImages {
    pub motion: Image,
    pub reactive: Image,
    /// 窗口尺寸的结果。
    pub result: Image,
}

/// 一组配套的场景贴图。
pub struct Targets {
    /// 窗口尺寸。
    pub display: [u32; 2],
    /// 实际绘制尺寸。
    pub render: [u32; 2],
    /// 多重采样颜色；单采样时没有。
    pub color: Option<TextureView>,
    pub depth: Image,
    /// 单采样的场景颜色；直接画到窗口时没有。
    pub scene: Option<Image>,
    pub temporal: Option<TemporalImages>,
}

/// 决定多重采样颜色附件的附加用途：仅在设备报告临时附件可省内存且未开两遍剔除时标为 `TRANSIENT`。
/// 两遍剔除的第一遍必须保存颜色供第二遍读取，与 `TRANSIENT` 要求的 `StoreOp::Discard` 冲突。
pub(crate) fn msaa_color_usage(transient_saves_memory: bool, two_pass_cull: bool) -> TextureUsages {
    if transient_saves_memory && !two_pass_cull {
        TextureUsages::TRANSIENT
    } else {
        TextureUsages::empty()
    }
}

impl Targets {
    /// `linear` 表示场景写线性亮度，要先进中间画面再做后处理。
    /// `transient_color` 为真时将多重采样颜色附件标为 `TRANSIENT`；深度附件会被雾与超分读取，绝不标为临时。
    pub fn new(
        device: &Device,
        display: [u32; 2],
        scale: f32,
        output: Output,
        temporal: bool,
        linear: bool,
        transient_color: bool,
    ) -> Self {
        let render = scaled(display, scale);
        let single = |format| Output { format, samples: 1 };
        let depth = Output {
            format: DEPTH,
            samples: output.samples,
        };
        // 最高档的水面要复制一份画水之前的颜色和深度。
        let read = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_SRC;
        let color_extra = msaa_color_usage(transient_color, false);
        Self {
            display,
            render,
            color: (output.samples > 1).then(|| {
                texture(device, "scene samples", render, output, color_extra)
                    .create_view(&Default::default())
            }),
            // 超分的运动通道、高档和最高档的雾都要读深度；读不读由通道的 StoreOp 决定。
            depth: Image::with(device, "scene depth", render, depth, read),
            scene: (temporal || linear || render != display)
                .then(|| Image::with(device, "scene", render, single(output.format), read)),
            temporal: temporal.then(|| TemporalImages {
                motion: Image::new(device, "motion", render, single(MOTION)),
                reactive: Image::new(device, "reactive", render, single(REACTIVE)),
                result: Image::with(
                    device,
                    "upscaled",
                    display,
                    single(WIDE),
                    readable(TextureUsages::TEXTURE_BINDING | TextureUsages::STORAGE_BINDING),
                ),
            }),
        }
    }
}

/// 按比例缩小后的尺寸，至少 2 像素。比例为 1 时与窗口完全相同。
pub fn scaled(display: [u32; 2], scale: f32) -> [u32; 2] {
    display.map(|v| ((v as f32 * scale).round() as u32).clamp(v.min(2), v))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scaling_rounds_and_never_collapses() {
        assert_eq!(scaled([1921, 1081], 1.), [1921, 1081]);
        assert_eq!(scaled([1920, 1080], 0.5), [960, 540]);
        assert_eq!(scaled([3, 1], 0.33), [2, 1]);
    }

    #[test]
    fn msaa_color_is_transient_only_when_helpful_and_single_pass() {
        assert_eq!(msaa_color_usage(true, false), TextureUsages::TRANSIENT);
        assert_eq!(msaa_color_usage(true, true), TextureUsages::empty());
        assert_eq!(msaa_color_usage(false, false), TextureUsages::empty());
        assert_eq!(msaa_color_usage(false, true), TextureUsages::empty());
    }

    #[test]
    fn depth_is_never_transient_while_color_follows_flag() {
        let Ok(s) =
            crate::device::Screen::open(None, [64, 64], false, crate::UpscaleMethod::General)
        else {
            return;
        };
        if s.samples <= 1 {
            return;
        }
        let out = s.output();
        for transient in [false, true] {
            let t = Targets::new(&s.device, [64, 64], 1., out, false, false, transient);
            let color = t.color.as_ref().expect("MSAA color").texture().usage();
            let depth = t.depth.texture.usage();
            assert_eq!(color.contains(TextureUsages::TRANSIENT), transient);
            assert!(color.contains(TextureUsages::RENDER_ATTACHMENT));
            assert!(!depth.contains(TextureUsages::TRANSIENT));
        }
    }
}
