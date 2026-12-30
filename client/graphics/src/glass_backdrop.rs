//! 界面与世界之间的独立玻璃背景通道。

mod blur;

use self::blur::Blur;
use crate::voxel::pack::Tier;
use crate::{guarded, Renderer};
use egui::epaint::{ClippedShape, RectShape};
use egui::{Id, Shape, TextureId};
use std::sync::Arc;
use wgpu::*;

// 与 mw-uipaint 约定的占位贴图。面板原有深色底板先于此叠层绘制。
const BACKDROP_TEXTURE: TextureId = TextureId::User(u64::MAX);

pub(super) struct GlassBackdrop {
    preference: Option<bool>,
    blur: Option<Blur>,
    failed: bool,
}

impl GlassBackdrop {
    pub(super) fn new() -> Self {
        // 未指定时跟随光影档位，基础档和低档默认关闭。
        let preference = match std::env::var("MW_GLASS_BACKDROP").as_deref() {
            Ok("0") => Some(false),
            Ok("1") => Some(true),
            _ => None,
        };
        Self {
            preference,
            blur: None,
            failed: false,
        }
    }

    fn record(
        &mut self,
        device: &Device,
        hud: &mut egui_wgpu::Renderer,
        encoder: &mut CommandEncoder,
        world: &TextureView,
    ) -> Result<TextureId, String> {
        if self.blur.is_none() {
            self.blur = Some(guarded(device, || Blur::new(device))?);
        }
        self.blur
            .as_mut()
            .unwrap()
            .record(device, hud, encoder, world)
    }
}

impl Renderer {
    pub(super) fn draw_glass_backdrop(
        &mut self,
        encoder: &mut CommandEncoder,
        ctx: &egui::Context,
        world: &TextureView,
        shapes: &mut [ClippedShape],
    ) {
        let default = self
            .voxel
            .as_ref()
            .is_some_and(|v| matches!(v.tier(), Tier::Medium | Tier::High | Tier::Top));
        let world_texture = world.texture();
        let supported = cfg!(any(
            target_os = "windows",
            target_os = "linux",
            target_os = "macos"
        )) && !self.glass_backdrop.failed
            && self.glass_backdrop.preference.unwrap_or(default)
            && world_texture
                .usage()
                .intersects(TextureUsages::COPY_SRC | TextureUsages::TEXTURE_BINDING)
            && matches!(
                world_texture.format(),
                TextureFormat::Rgba8Unorm | TextureFormat::Bgra8Unorm
            );
        let key = Id::new("mw-glass-backdrop");
        let was_supported = ctx.data(|data| data.get_temp::<bool>(key).unwrap_or(false));
        if !supported && !was_supported {
            return;
        }

        let requested = shapes.iter().any(|shape| panel(&shape.shape).is_some());
        let id = if supported && requested {
            if let Some(timer) = &self.screen.timer {
                timer.mark(encoder, "scene-overlays");
            }
            match self
                .glass_backdrop
                .record(&self.screen.device, &mut self.hud, encoder, world)
            {
                Ok(id) => {
                    if let Some(timer) = &self.screen.timer {
                        timer.mark(encoder, "glass-backdrop");
                    }
                    Some(id)
                }
                Err(err) => {
                    self.glass_backdrop.failed = true;
                    eprintln!("玻璃背景模糊不可用：{err}");
                    None
                }
            }
        } else {
            None
        };

        // 界面先于场景绘制准备好，降档的第一帧可能还带着模糊请求。
        // 去掉叠层即可回到原有面板底色。
        if requested {
            for clipped in shapes {
                if let Some(rect) = panel(&clipped.shape) {
                    clipped.shape = id.map_or(Shape::Noop, |id| {
                        let mut rect = rect.clone();
                        Arc::make_mut(rect.brush.as_mut().unwrap()).fill_texture_id = id;
                        Shape::Rect(rect)
                    });
                }
            }
        }
        let supported = supported && !self.glass_backdrop.failed;
        if !supported {
            if let Some(blur) = self.glass_backdrop.blur.take() {
                blur.free(&mut self.hud);
            }
        }
        if supported != was_supported {
            ctx.data_mut(|data| data.insert_temp(key, supported));
            ctx.request_repaint();
        }
    }
}

fn panel(shape: &Shape) -> Option<&RectShape> {
    match shape {
        Shape::Rect(rect)
            if rect
                .brush
                .as_ref()
                .is_some_and(|brush| brush.fill_texture_id == BACKDROP_TEXTURE) =>
        {
            Some(rect)
        }
        _ => None,
    }
}
