//! 通过真实按钮、输入框、样板人和本机目录走一遍编辑。不打开窗口或接触玩家数据。
use egui::{pos2, vec2, Context, Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect};
use mw_desktop::fitting::{Motion, Room, Window};
use std::fs;
use std::path::{Path, PathBuf};

fn base() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/packs/default")
}

struct Session {
    ctx: Context,
    win: Window,
    screen: Rect,
    labels: Vec<(String, Pos2)>,
    file: PathBuf,
    time: f64,
    closed: bool,
}

impl Session {
    fn open(dir: &Path, size: (f32, f32)) -> Self {
        let file = dir.join("outfit.txt");
        let id = fs::read_to_string(&file).unwrap_or_else(|_| "smith".into());
        let room = Room::open_in(&[base()], &id, dir.to_path_buf()).unwrap();
        let mut s = Self {
            ctx: Context::default(),
            win: Window::ready(room, Motion::Idle),
            screen: Rect::from_min_size(Pos2::ZERO, vec2(size.0, size.1)),
            labels: Vec::new(),
            file,
            time: 0.,
            closed: false,
        };
        s.frame(vec![]);
        s
    }

    fn frame(&mut self, events: Vec<Event>) {
        assert!(!self.closed);
        self.time += 0.05;
        let raw = RawInput {
            screen_rect: Some(self.screen),
            time: Some(self.time),
            events,
            ..Default::default()
        };
        let out = self.ctx.run_ui(raw, |ui| {
            self.closed = self.win.show(ui, |id| {
                fs::write(&self.file, id).map_err(|e| e.to_string())
            });
        });
        self.labels.clear();
        for item in out.shapes {
            if let egui::Shape::Text(t) = item.shape {
                let center = t.pos + t.galley.size() * 0.5;
                if item.clip_rect.contains(center) && self.screen.contains(center) {
                    self.labels.push((t.galley.text().to_owned(), center));
                }
            }
        }
    }

    fn at(&self, label: &str) -> Pos2 {
        self.labels
            .iter()
            .find(|(s, _)| s == label)
            .unwrap_or_else(|| panic!("{label} {:?}", self.labels))
            .1
    }

    fn click(&mut self, p: Pos2) {
        for pressed in [true, false] {
            self.frame(vec![
                Event::PointerMoved(p),
                Event::PointerButton {
                    pos: p,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                },
            ]);
        }
        if !self.closed {
            self.frame(vec![]);
        }
    }

    fn press(&mut self, label: &str) {
        self.click(self.at(label));
    }

    fn drag_x(&mut self, row: &str) {
        let p = pos2(710., self.at(row).y + 23.);
        let button = |pos, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        self.frame(vec![Event::PointerMoved(p)]);
        self.frame(vec![button(p, true)]);
        self.frame(vec![Event::PointerMoved(p + vec2(10., 0.))]);
        let q = p + vec2(26., 0.);
        self.frame(vec![Event::PointerMoved(q)]);
        self.frame(vec![button(q, false)]);
        self.frame(vec![]);
    }

    fn escape(&mut self) {
        self.frame(vec![Event::Key {
            key: Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }]);
    }
}

#[test]
fn editor_is_reachable_and_cancel_never_writes() {
    for size in [
        (640., 320.),
        (844., 420.),
        (960., 540.),
        (1280., 800.),
        (390., 780.),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let mut s = Session::open(dir.path(), size);
        s.press("编辑副本");
        s.press("奔跑");
        s.press("跳跃");
        if size.1 <= 420. || size.0 < 400. {
            let pos = s.at("尺寸");
            s.frame(vec![
                Event::PointerMoved(pos),
                Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    phase: egui::TouchPhase::Move,
                    delta: vec2(0., -520.),
                    modifiers: Modifiers::NONE,
                },
            ]);
            for _ in 0..5 {
                s.frame(vec![]);
            }
            s.press("全部还原");
        }
        s.press("另存为");
        assert!(!s.closed);
        s.press("个人方案名称");
        s.frame(vec![Event::Text("临时".into())]);
        s.escape();
        s.frame(vec![]);
        assert!(!s.closed);
        s.at("另存为");
        s.press("取消");
        s.at("编辑副本");
        s.press("取消");
        assert!(s.closed);
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
    }
}

#[test]
fn pick_edit_save_apply_and_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let source = fs::read(base().join("models/players.json")).unwrap();
    let mut s = Session::open(dir.path(), (1024., 720.));
    s.press("编辑副本");
    s.at("9 · 上衣");
    s.click(pos2(326., 195.));
    assert!(
        !s.labels.iter().any(|(t, _)| t == "9 · 上衣"),
        "{:?}",
        s.labels
    );
    s.press("自发光");
    s.press("还原部件");
    let index = s
        .labels
        .iter()
        .find_map(|(s, _)| s.split_once(" · ")?.0.parse::<usize>().ok())
        .unwrap()
        - 1;
    s.drag_x("尺寸");
    s.drag_x("中心位置");
    s.click(pos2(876., s.at("用料").y + 72.));
    s.at("背包");
    s.press("自发光");
    s.press("个人方案名称");
    s.frame(vec![Event::Text("远行".into())]);
    s.press("另存为");
    assert!(!s.file.exists());
    assert!(!s.closed);
    s.press("应用");
    assert!(s.closed);
    let id = fs::read_to_string(&s.file).unwrap();
    assert!(id.starts_with("local_"));
    let file = dir.path().join("outfits").join(format!("{id}.json"));
    let saved = fs::read(&file).unwrap();
    let data: serde_json::Value = serde_json::from_slice(&saved).unwrap();
    assert_eq!(data["models"][&id]["name"], "远行");
    let original: serde_json::Value = serde_json::from_slice(&source).unwrap();
    let part = &data["models"][&id]["parts"][index];
    let before = &original["models"]["smith"]["parts"][index];
    let x = |p: &serde_json::Value, key: &str| p[key][0].as_f64().unwrap();
    let width = |p: &serde_json::Value| x(p, "to") - x(p, "from");
    let center = |p: &serde_json::Value| (x(p, "from") + x(p, "to")) / 2.;
    assert!(width(part) > width(before) + 0.1 && center(part) > center(before) + 0.1);
    assert_eq!(part["texture"], "pack");
    assert!(part.get("faces").is_none());
    assert_eq!(part["glow"], true);
    let mut s = Session::open(dir.path(), (1024., 720.));
    s.at("远行");
    s.press("编辑副本");
    s.press("全部还原");
    s.press("取消");
    assert_eq!(fs::read(&file).unwrap(), saved);
    assert_eq!(
        fs::read(base().join("models/players.json")).unwrap(),
        source
    );
    fs::write(file, "{").unwrap();
    let mut s = Session::open(dir.path(), (1024., 720.));
    assert!(s
        .labels
        .iter()
        .any(|(t, _)| t.contains("已跳过无效个人方案")));
    s.press("应用");
    assert_eq!(fs::read_to_string(s.file).unwrap(), "smith");
}
