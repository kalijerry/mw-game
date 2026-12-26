//! 从 `shell` 拆出：`Shell` 窗口与渲染宿主构造。

use super::super::pacer::Pacer;
use super::Shell;
use crate::render_host::open_backend;
use mw_ui::settings::GraphicsBackend;
use std::sync::Arc;
use winit::{dpi::LogicalSize, event_loop::ActiveEventLoop, window::Window};

impl Shell {
    pub(crate) fn open_sized(
        events: &ActiveEventLoop,
        compat: bool,
        size: [f64; 2],
    ) -> Result<Self, String> {
        Self::open_sized_with_backend(events, compat, size, Some(GraphicsBackend::Auto))
            .map(|(shell, _)| shell)
    }

    pub(crate) fn open_sized_with_backend(
        events: &ActiveEventLoop,
        compat: bool,
        size: [f64; 2],
        backend: Option<GraphicsBackend>,
    ) -> Result<(Self, Option<String>), String> {
        let attrs = Window::default_attributes()
            .with_title(format!("mw-game {}", crate::build_tag()))
            .with_inner_size(LogicalSize::new(size[0], size[1]))
            .with_min_inner_size(LogicalSize::new(960., 600.));
        let window = Arc::new(events.create_window(attrs).map_err(|e| e.to_string())?);
        let dark = window.theme() == Some(winit::window::Theme::Dark);
        crate::storage::SYSTEM_DARK.store(dark, std::sync::atomic::Ordering::Relaxed);
        let settings = crate::storage::load_settings().0;
        let (gpu, notice) = open_backend(
            window.clone(),
            window.inner_size().into(),
            &settings,
            backend,
            compat,
        )?;
        crate::probe::attach_gpu(&*gpu);
        let ctx = egui::Context::default();
        let skin = crate::storage::init_gui(&ctx);
        let gui = egui_winit::State::new(
            ctx,
            egui::ViewportId::ROOT,
            &window,
            Some(window.scale_factor() as f32),
            window.theme(),
            None,
        );
        let mut sfx = crate::sfx::Sfx::open_with_device(
            crate::voxel_pack::pack_dir(),
            settings.output_device.as_deref(),
        );
        sfx.apply_settings(&settings);
        sfx.set_focused(window.has_focus());
        window.request_redraw();
        let pacer = Pacer::new();
        Ok((
            Self {
                window,
                gui,
                gpu,
                pacer,
                sfx,
                skin,
                backdrop: None,
            },
            notice,
        ))
    }
}
