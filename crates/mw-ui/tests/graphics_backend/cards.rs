//! 渲染器卡片：点选、重启提示、启用失败与键盘操作。只在有第二套渲染器的平台上编译。

use super::*;
use mw_ui::Key;

const NATIVE: (GraphicsBackend, &str, &str) = if cfg!(target_os = "macos") {
    (
        GraphicsBackend::NativeMetal,
        "settings.renderer.metal.name",
        "Metal (native)",
    )
} else {
    (
        GraphicsBackend::NativePipeline,
        "settings.renderer.pipeline.name",
        "Vulkan (native)",
    )
};

fn started(backend: GraphicsBackend, active: &str) -> Menu {
    let settings = Settings {
        graphics_backend: backend,
        active_backend: Some(active.into()),
        startup: Some(StartupDevice {
            backend,
            lamp_ray_query: false,
        }),
        ..Settings::default()
    };
    let mut menu = page((960., 2000.), settings);
    click(&mut menu, &tr("settings.tab.lighting"));
    menu
}

fn has(menu: &Menu, key: &str) -> bool {
    draw(menu).texts().any(|s| s == tr(key))
}

#[test]
fn picking_a_card_waits_for_a_restart_and_back_again() {
    let (backend, name, active) = NATIVE;
    let mut menu = started(GraphicsBackend::Auto, "Vulkan");
    let actions = click(&mut menu, &tr(name));
    assert!(matches!(actions.as_slice(), [UiAction::SettingsChanged(_)]));
    assert_eq!(menu.settings.graphics_backend, backend);
    assert!(has(&menu, "settings.renderer.state.next_start"));
    assert!(!has(&menu, "shaderpack.open"));
    let button = tr("settings.restart.button");
    assert_eq!(click(&mut menu, &button), vec![UiAction::Restart]);
    click(&mut menu, &tr("settings.renderer.builtin.name"));
    assert!(!has(&menu, "settings.restart.button"));
    assert!(has(&menu, "shaderpack.open"));

    let mut menu = started(backend, active);
    assert!(has(&menu, "settings.renderer.state.in_use"));
    assert!(!has(&menu, "settings.restart.button"));
    click(&mut menu, &tr("settings.renderer.builtin.name"));
    assert_eq!(menu.settings.graphics_backend, GraphicsBackend::Auto);
    assert!(has(&menu, "settings.restart.button"));
}

#[test]
fn a_renderer_that_failed_to_start_says_so_and_keeps_usable_options() {
    let menu = started(NATIVE.0, "Vulkan");
    assert!(has(&menu, "settings.renderer.state.failed"));
    assert!(!has(&menu, "settings.restart.button"));
    assert!(has(&menu, "shaderpack.open"));
}

#[test]
fn the_keyboard_reaches_the_cards() {
    let mut menu = page((400., 360.), Settings::default());
    for key in [Key::Tab, Key::Down, Key::Enter] {
        menu.event(&UiEvent::Key(key));
    }
    assert_eq!(menu.settings.graphics_backend, NATIVE.0);
}
