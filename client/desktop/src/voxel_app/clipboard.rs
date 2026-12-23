//! 剪贴板动作宿主分发：在 `egui` 宿主层处理 `CopyClipboard` 与 `RequestPaste`。
//!
//! `mw-ui` 保持零平台剪贴板依赖（遵守决策 0003），所有剪贴板读写由此辅助模块统一委托。
#![forbid(unsafe_code)]

use mw_ui::UiAction;

/// 将剪贴板相关的 [`UiAction`] 分发到 `egui::Context`；已处理返回 `true`。
pub(crate) fn handle_clipboard_action(ctx: &egui::Context, action: &UiAction) -> bool {
    match action {
        UiAction::CopyClipboard(text) => {
            ctx.copy_text(text.clone());
            true
        }
        UiAction::RequestPaste => {
            ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaste);
            true
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::handle_clipboard_action;
    use mw_ui::UiAction;

    #[test]
    fn copy_and_request_paste_emit_egui_clipboard_commands() {
        let ctx = egui::Context::default();
        let copy_out = ctx.run_ui(egui::RawInput::default(), |ui| {
            assert!(handle_clipboard_action(
                ui.ctx(),
                &UiAction::CopyClipboard("{\"version\":1}".into())
            ));
        });
        assert!(copy_out
            .platform_output
            .commands
            .iter()
            .any(|cmd| matches!(cmd, egui::OutputCommand::CopyText(t) if t == "{\"version\":1}")));

        let paste_out = ctx.run_ui(egui::RawInput::default(), |ui| {
            assert!(handle_clipboard_action(ui.ctx(), &UiAction::RequestPaste));
        });
        let has_paste = paste_out.viewport_output.values().any(|vp| {
            vp.commands
                .iter()
                .any(|cmd| matches!(cmd, egui::ViewportCommand::RequestPaste))
        });
        assert!(
            has_paste,
            "RequestPaste 必须向视口发送 ViewportCommand::RequestPaste"
        );
        assert!(!handle_clipboard_action(&ctx, &UiAction::BookmarksChanged));
    }
}
