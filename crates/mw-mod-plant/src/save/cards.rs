//! 工艺卡的存档格式：张数，再逐张记配方键、三个参数和主方向。分数读回时按窗口重算。

use mw_process_window::{Card, Goal, Library, Settings, Window};

const GOALS: [Goal; 3] = [Goal::Speed, Goal::Material, Goal::Power];

pub(super) fn put(out: &mut Vec<u8>, cards: &Library) {
    out.extend((cards.iter().count() as u32).to_le_bytes());
    for (key, card) in cards.iter() {
        out.extend((key.len() as u16).to_le_bytes());
        out.extend(key.as_bytes());
        out.extend(card.settings.0);
        let goal = GOALS.iter().position(|&g| g == card.goal);
        out.push(goal.unwrap_or(0) as u8);
    }
}

pub(super) fn take(bytes: &mut &[u8]) -> Option<Library> {
    let mut next = |n: usize| {
        let (head, tail) = bytes.split_at_checked(n)?;
        *bytes = tail;
        Some(head)
    };
    let count = u32::from_le_bytes(next(4)?.try_into().ok()?);
    let mut out = Library::default();
    for _ in 0..count {
        let len = u16::from_le_bytes(next(2)?.try_into().ok()?);
        let key = std::str::from_utf8(next(len.into())?).ok()?;
        let settings = Settings(next(3)?.try_into().ok()?);
        let goal = *GOALS.get(usize::from(next(1)?[0]))?;
        // 窗口改过、这张卡已经不够格时丢掉它，不算坏档。
        if let Some(card) = Card::fix(Window::of(key), settings, goal) {
            out.store(key, card);
        }
    }
    Some(out)
}
