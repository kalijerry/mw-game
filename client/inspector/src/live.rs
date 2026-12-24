//! 正在运行的游戏：每秒向它要一份当前状况。窗口画的和“复制给 AI”的是同一段文字。

use crate::state::State;
use egui::{RichText, ScrollArea, Ui};
use serde_json::json;

/// 最近一次要到的结果。
#[derive(Default)]
pub struct Live {
    pub text: String,
    /// 要不到时的原因；上一份文字留着。
    pub error: Option<String>,
    /// 上一次复制的结果。
    copied: Option<Result<(), String>>,
    /// 要活得和程序一样久：有的系统上放掉它，剪贴板内容就没了。
    clipboard: Option<arboard::Clipboard>,
}

impl Live {
    fn copy(&mut self) {
        let put = |live: &mut Self| {
            if live.clipboard.is_none() {
                live.clipboard = Some(arboard::Clipboard::new()?);
            }
            match &mut live.clipboard {
                Some(c) => c.set_text(live.text.clone()),
                None => Ok(()),
            }
        };
        self.copied = Some(put(self).map_err(|e| e.to_string()));
    }

    pub fn update(&mut self, got: Result<String, String>) {
        match got {
            Ok(text) => {
                self.text = text;
                self.error = None;
            }
            Err(e) => self.error = Some(e),
        }
    }
}

/// 向游戏要一份。
pub fn fetch() -> Result<String, String> {
    let reply = mw_telemetry::client::ask(json!({"cmd": "diag"}))?;
    match reply["text"].as_str() {
        Some(text) => Ok(text.to_owned()),
        None => Err(reply["error"].as_str().unwrap_or("游戏没有回应").to_owned()),
    }
}

pub fn show(ui: &mut Ui, state: &mut State) {
    let Some(live) = &mut state.live else {
        return;
    };
    ui.horizontal(|ui| {
        if ui.button(RichText::new("复制给 AI").strong()).clicked() {
            live.copy();
        }
        match &live.copied {
            Some(Ok(())) => ui.weak("已复制，直接粘贴发出去"),
            Some(Err(e)) => ui.weak(format!("复制不了（{e}），可以框选下面的文字")),
            None => ui.weak("把下面这段复制下来发给 AI"),
        };
    });
    match &live.error {
        Some(e) => ui.colored_label(egui::Color32::from_rgb(230, 120, 110), e),
        None => ui.label("实时数据，每秒更新"),
    };
    ui.separator();
    ScrollArea::both().auto_shrink(false).show(ui, |ui| {
        ui.monospace(&live.text);
    });
}
