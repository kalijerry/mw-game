//! 测试用的替身宿主数据，和像玩家一样点画出来的文字的小台架。

use crate::draw::{Align, DrawCmd, DrawList};
use crate::input::{Button, Key, UiEvent};
use crate::settings::picture::BUILTIN_PACK;
use crate::shader_packs::*;

pub(super) const SIZE: (f32, f32) = (750.0, 474.0);
pub(super) const SMALL: (f32, f32) = (420.0, 320.0);

pub(super) struct Screen {
    pub(super) page: ShaderPackPage,
    pub(super) s: Settings,
    pub(super) size: (f32, f32),
}

pub(super) fn file(role: FileRole, path: &str) -> NativeFile {
    NativeFile {
        role,
        path: path.into(),
        full_path: format!("D:/packs/sample/{path}"),
        size: 4096,
        sha256: "ab".repeat(32),
        purpose: "sky".into(),
        shared_with: Vec::new(),
        allowed: false,
    }
}

pub(super) fn library() -> NativeLibrary {
    NativeLibrary {
        files: vec![
            file(FileRole::Main, "bin/sample_sky.dll"),
            file(FileRole::Dependency, "bin/dep.dll"),
        ],
        uses: vec![LibraryUse {
            name: "天空调色".into(),
            required: false,
        }],
        grant: GrantState::NotAsked,
        platform: "Windows x64".into(),
        interface: "1".into(),
        module_version: "0.1".into(),
        publisher: Publisher::Unsigned,
        digest: "d1".into(),
        changes: Vec::new(),
        blocked: None,
    }
}

pub(super) fn host(library: NativeLibrary) -> ShaderPackView {
    let row = PackRow {
        key: "local:sample".into(),
        name: "示例光影".into(),
        version: "1.0".into(),
        source: "D:/packs/sample".into(),
        status: PackStatus::Ready,
        builtin: false,
        effects: Vec::new(),
        libraries: vec![library],
        diagnostics: Vec::new(),
    };
    ShaderPackView {
        backend: "native".into(),
        in_use: Some(BUILTIN_PACK.into()),
        basic_only: false,
        packs: vec![row],
        import: Availability::Ready,
    }
}

impl Screen {
    pub(super) fn new(view: Option<ShaderPackView>) -> Self {
        let mut page = ShaderPackPage::default();
        page.open();
        if let Some(v) = view {
            page.set_view(v);
        }
        Self {
            page,
            s: Settings::default(),
            size: SIZE,
        }
    }

    pub(super) fn drawn(&self) -> DrawList {
        let mut out = DrawList::default();
        self.page.draw(self.size, (-1.0, -1.0), &self.s, &mut out);
        out
    }

    /// 画面上文字和 `label` 完全一样的最后一处（授权框盖在页面上，取后画的）。
    pub(super) fn find(&self, label: &str) -> Option<(f32, f32)> {
        self.drawn().cmds.iter().rev().find_map(|c| match c {
            DrawCmd::Text {
                x, y, text, align, ..
            } if text == label => Some(match align {
                Align::Left => (x + 2.0, y + 2.0),
                Align::Right => (x - 2.0, y + 2.0),
                Align::Center => (*x, y + 2.0),
            }),
            _ => None,
        })
    }

    pub(super) fn shows(&self, part: &str) -> bool {
        self.drawn()
            .cmds
            .iter()
            .any(|c| matches!(c, DrawCmd::Text { text, .. } if text.contains(part)))
    }

    pub(super) fn send(&mut self, at: (f32, f32), ev: UiEvent) -> PageOutcome {
        self.page.event(self.size, at, &ev, &mut self.s)
    }

    pub(super) fn key(&mut self, key: Key) -> PageOutcome {
        self.send((-1.0, -1.0), UiEvent::Key(key))
    }

    pub(super) fn click_at(&mut self, at: (f32, f32)) -> PageOutcome {
        let ev = UiEvent::Press {
            button: Button::Left,
            shift: false,
        };
        self.send(at, ev)
    }

    pub(super) fn click(&mut self, key: &str) -> PageOutcome {
        let label = crate::i18n::tr(key);
        let at = self
            .find(&label)
            .unwrap_or_else(|| panic!("找不到 {label}"));
        self.click_at(at)
    }
}
