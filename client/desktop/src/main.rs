#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
mod app;
mod hud;
mod runtime;
mod session;
mod storage;

use hud::Panel;
use mw_graphics::Renderer;
use mw_scene::world::{Change, Channel, Face, World};
use session::Session;
use std::{env, path::Path};

fn smoke() -> Result<(), String> {
    let mut w = World::new(true);
    let before = w.save();
    if w.plan(15_000)["shortage"] != 5000 || w.save() != before {
        return Err("制作预览异常".into());
    }
    let cell = [1, 0, 0];
    w.change_face(cell, Channel::Item, Face::Left, Change::Disable)?;
    if w.links() != 27 {
        return Err("物品输入面没有关闭".into());
    }
    w.change_face(cell, Channel::Item, Face::Left, Change::Previous)?;
    w.toggle_output(cell)?;
    let mut manual = World::restore(&w.save())?;
    manual.advance(12_000);
    if manual.view()["stock"] != 3000 {
        return Err("关闭自动输出后仍然出料".into());
    }
    manual.eject_once(cell)?;
    if manual.view()["stock"] != 3100 || manual.eject_once(cell).is_ok() {
        return Err("手动出料异常".into());
    }
    w.toggle_output(cell)?;
    if w.save() != before {
        return Err("接口未能恢复初始状态".into());
    }
    w.toggle_power()?;
    w.advance(90_000);
    let mut restored = World::restore(&w.save())?;
    if restored.view() != w.view() || w.view()["delivered"] != 3000 {
        return Err("存档恢复失败".into());
    }
    restored.toggle_power()?;
    restored.advance(840_000);
    if restored.view()["stock"] != 10000 {
        return Err("交付失败".into());
    }
    restored.command("collect", 0)?;
    if restored.view()["stock"] != 0 {
        return Err("提货失败".into());
    }
    Ok(())
}

fn snapshot(serial: bool, compat: bool, panel: Panel, path: &Path) -> Result<(), String> {
    let mut game = Session::new(serial);
    game.panel = panel;
    if matches!(panel, Panel::Machine(..)) {
        game.world.yaw = 0.;
        game.world.advance(6_000);
    }
    let ctx = egui::Context::default();
    storage::fonts(&ctx);
    let mut gpu = Renderer::offscreen([1600, 1000], compat)?;
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1600., 1000.),
        )),
        ..Default::default()
    };
    game.render(&mut gpu, &ctx, input, Some(path))?;
    Ok(())
}

fn run() -> Result<(), String> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let has = |key: &str| args.iter().any(|v| v == key);
    if has("--smoke") {
        return smoke();
    }
    let serial = has("--serial");
    let compat = has("--compat");
    for (arg, panel) in [
        ("--snapshot", Panel::Play),
        ("--snapshot-orders", Panel::Orders),
        ("--snapshot-machine", Panel::Machine([1, 0, 0], None)),
        (
            "--snapshot-sides",
            Panel::Machine([1, 0, 0], Some(Channel::Item)),
        ),
        ("--snapshot-plan", Panel::Confirm(15_000)),
    ] {
        if let Some(i) = args.iter().position(|v| v == arg) {
            return snapshot(
                serial,
                compat,
                panel,
                Path::new(args.get(i + 1).ok_or("请指定截图路径")?),
            );
        }
    }
    app::run(serial, compat)
}

fn main() -> std::process::ExitCode {
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            std::process::ExitCode::FAILURE
        }
    }
}

#[test]
fn outage_and_collection() {
    smoke().unwrap();
}
