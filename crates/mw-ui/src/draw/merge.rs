//! [`DrawList`] 的合并、水平偏移、裁切栈校验与文本查询辅助方法。

use super::list::DrawList;
use super::DrawCmd;

impl DrawList {
    /// 校验当前命令流中的所有 `PushClip` / `PopClip` 是否严格成对闭合且无下溢。
    pub fn clips_balanced(&self) -> bool {
        let mut depth: usize = 0;
        for cmd in &self.cmds {
            match cmd {
                DrawCmd::PushClip { .. } => depth += 1,
                DrawCmd::PopClip => {
                    if depth == 0 {
                        return false;
                    }
                    depth -= 1;
                }
                _ => {}
            }
        }
        depth == 0
    }

    /// 不带水平偏移地合并另一个 [`DrawList`]，完整保留其命令与皮肤区间。
    pub fn append(&mut self, other: DrawList) {
        let offset = self.cmds.len();
        self.cmds.extend(other.cmds);
        self.skins.extend(other.skins.into_iter().map(|mut s| {
            s.start += offset;
            s.end += offset;
            s
        }));
        if let Some(hints) = other.semantics {
            if !hints.is_empty() {
                self.semantics.get_or_insert_with(Vec::new).extend(hints);
            }
        }
    }

    /// 把 `other` 横移 `dx` 后接在后面，同时保留并偏移皮肤区间。铺满 `full_width` 的底色不移。
    pub fn append_shifted(&mut self, other: DrawList, dx: f32, full_width: f32) {
        let offset = self.cmds.len();
        self.cmds
            .extend(other.cmds.into_iter().map(|c| shift_cmd(c, dx, full_width)));
        self.skins.extend(other.skins.into_iter().map(|mut s| {
            s.start += offset;
            s.end += offset;
            if s.rect.w < full_width {
                s.rect.x += dx;
            }
            s
        }));
        if let Some(hints) = other.semantics {
            if !hints.is_empty() {
                self.semantics
                    .get_or_insert_with(Vec::new)
                    .extend(hints.into_iter().map(|mut h| {
                        if h.rect.w < full_width {
                            h.rect.x += dx;
                        }
                        h
                    }));
            }
        }
    }

    /// 遍历所有文本命令中的字符串内容。
    pub fn texts(&self) -> impl Iterator<Item = &str> {
        self.cmds.iter().filter_map(|c| match c {
            DrawCmd::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
    }
}

fn shift_cmd(mut cmd: DrawCmd, dx: f32, full_width: f32) -> DrawCmd {
    match &mut cmd {
        DrawCmd::Fill { rect, .. } | DrawCmd::FillRounded { rect, .. } if rect.w >= full_width => {}
        DrawCmd::Fill { rect, .. }
        | DrawCmd::Frame { rect, .. }
        | DrawCmd::FillRounded { rect, .. }
        | DrawCmd::FrameRounded { rect, .. }
        | DrawCmd::Gradient { rect, .. }
        | DrawCmd::Shadow { rect, .. }
        | DrawCmd::HighlightEdge { rect, .. }
        | DrawCmd::PushClip { rect }
        | DrawCmd::Icon { rect, .. }
        | DrawCmd::Item { rect, .. } => rect.x += dx,
        DrawCmd::Text { x, .. } => *x += dx,
        DrawCmd::Polyline { points, .. } => {
            for p in points {
                p[0] += dx;
            }
        }
        DrawCmd::Arc { center, .. } | DrawCmd::Sector { center, .. } => center[0] += dx,
        DrawCmd::PopClip => {}
    }
    cmd
}
