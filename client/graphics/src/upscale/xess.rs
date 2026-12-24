//! 厂商提供的 XeSS-SR，只在 Vulkan 上接入。
//!
//! 库自己往命令缓冲里录命令，`wgpu` 的编码器不能和底层调用混用，
//! 因此每帧单开一个编码器，由调用方插在运动信息之后提交。
//! 库要求初始化、录制和销毁都在同一个线程，所以上下文等到渲染线程第一次定尺寸时才建。
use super::{Inputs, Upscaler, QUEUE};
use ash::vk;
use library::{check, Context, Execute, Init, Picture, Size, LDR, PRESETS, RESPONSIVE};
use std::sync::Arc;
use wgpu::hal::api::Vulkan;
use wgpu::*;

mod library;
mod open;

pub use library::{installed, Library};
pub use open::open;
mod hand_over_ops;

/// 初始化标志。显示空间的颜色要标明，线性亮度是库的默认输入。
fn flags(linear: bool) -> u32 {
    if linear {
        RESPONSIVE
    } else {
        LDR | RESPONSIVE
    }
}

pub struct Xess {
    device: Device,
    library: Arc<Library>,
    /// 输入是不是线性亮度，初始化时定下。
    linear: bool,
    context: Option<Context>,
    /// 定尺寸的结果；失败原因留到录制时交出去。
    ready: Result<[Size; 2], String>,
    images: Option<Images>,
}

// SAFETY: 上下文由渲染线程创建，此后只经 `&mut Xess` 在那个线程使用和销毁；
// 编译线程移交过来时还没有上下文。
unsafe impl Send for Xess {}

/// 这一组尺寸用到的贴图和视图。库只拿到底层句柄，`wgpu` 不知道它们在用，
/// 所以一直留到显卡做完、换尺寸或销毁时。
struct Images {
    textures: [Texture; 5],
    views: [TextureView; 5],
}

impl Xess {
    pub fn new(device: &Device, library: Arc<Library>, linear: bool) -> Self {
        Self {
            device: device.clone(),
            library,
            linear,
            context: None,
            ready: Err("XeSS-SR 还没有设定尺寸".into()),
            images: None,
        }
    }

    /// 等显卡做完已提交的工作。
    fn idle(&self) -> Result<(), String> {
        self.device
            .poll(PollType::wait_indefinitely())
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    fn context(&mut self) -> Result<Context, String> {
        if let Some(context) = self.context {
            return Ok(context);
        }
        let mut made = std::ptr::null_mut();
        // SAFETY: 三个句柄属于同一台设备，`self.device` 保证它们比上下文活得久。
        unsafe {
            let hal = self.device.as_hal::<Vulkan>().ok_or("不是 Vulkan 设备")?;
            let instance = hal.shared_instance().raw_instance().handle();
            let (physical, device) = (hal.raw_physical_device(), hal.raw_device().handle());
            let code = (self.library.api.create)(instance, physical, device, &mut made);
            check("创建", code)?;
        }
        self.context = Some(made);
        Ok(made)
    }

    fn fit(&mut self, render: [u32; 2], display: [u32; 2]) -> Result<[Size; 2], String> {
        self.idle()?;
        self.images = None;
        // 初始化时库会自己提交上传命令，不能和别的线程同时用队列。
        let _queue = QUEUE.lock().unwrap_or_else(|e| e.into_inner());
        let context = self.context()?;
        let (input, output) = (Size::from(render), Size::from(display));
        let api = &self.library.api;
        // SAFETY: 上下文有效，指针都指向本函数里的局部变量，显卡已经空闲。
        unsafe {
            let preset = PRESETS.into_iter().find(|preset| {
                let [mut best, mut least, mut most] = [Size::default(); 3];
                let code =
                    (api.input_range)(context, &output, *preset, &mut best, &mut least, &mut most);
                code >= 0
                    && (input == best
                        || (least.x..=most.x).contains(&input.x)
                            && (least.y..=most.y).contains(&input.y))
            });
            let init = Init {
                output,
                preset: preset.ok_or("XeSS-SR 不接受这个渲染比例")?,
                flags: flags(self.linear),
                ..Default::default()
            };
            check("初始化", (api.init)(context, &init))?;
            // 贴图存的是画面比例，乘绘制尺寸得到像素；方向相同，指向上一帧。
            let code = (api.velocity_scale)(context, render[0] as f32, render[1] as f32);
            check("设置", code)?;
        }
        Ok([input, output])
    }
}

impl Drop for Xess {
    fn drop(&mut self) {
        if let Some(context) = self.context {
            if let Err(e) = self.idle() {
                eprintln!("XeSS-SR 销毁前等待显卡失败：{e}");
            }
            // SAFETY: 显卡已经空闲，之后不再使用这个上下文。
            unsafe { (self.library.api.destroy)(context) };
        }
    }
}

impl Images {
    fn new(i: &Inputs<'_>) -> Self {
        let textures = [i.color, i.motion, i.depth, i.reactive, i.result].map(Clone::clone);
        let views = textures
            .each_ref()
            .map(|t| t.create_view(&Default::default()));
        Self { textures, views }
    }

    fn matches(&self, i: &Inputs<'_>) -> bool {
        let now = [i.color, i.motion, i.depth, i.reactive, i.result];
        self.textures.iter().zip(now).all(|(a, b)| a == b)
    }

    fn picture(&self, at: usize) -> Result<Picture, String> {
        let (texture, view) = (&self.textures[at], &self.views[at]);
        let format = match texture.format() {
            TextureFormat::Rgba16Float => vk::Format::R16G16B16A16_SFLOAT,
            TextureFormat::Rg16Float => vk::Format::R16G16_SFLOAT,
            TextureFormat::Depth32Float => vk::Format::D32_SFLOAT,
            TextureFormat::R8Unorm => vk::Format::R8_UNORM,
            other => return Err(format!("XeSS-SR 不接受 {other:?} 贴图")),
        };
        let aspect = if texture.format().is_depth_stencil_format() {
            vk::ImageAspectFlags::DEPTH
        } else {
            vk::ImageAspectFlags::COLOR
        };
        // SAFETY: 只取句柄；贴图和视图由 `self` 留着。
        let (image, view) = unsafe {
            let gone = "拿不到底层贴图";
            let image = texture.as_hal::<Vulkan>().ok_or(gone)?.raw_handle();
            (image, view.as_hal::<Vulkan>().ok_or(gone)?.raw_handle())
        };
        Ok(Picture {
            view,
            image,
            range: vk::ImageSubresourceRange {
                aspect_mask: aspect,
                base_mip_level: 0,
                level_count: 1,
                base_array_layer: 0,
                layer_count: 1,
            },
            format,
            width: texture.width(),
            height: texture.height(),
        })
    }
}

#[cfg(test)]
mod tests;
