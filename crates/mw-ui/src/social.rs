//! 本地好友列表模型与房间邀请码只读视图（无外部中心账号平台依赖）。
//!
//! 仅管理本地好友备注、在线状态匹配与持久化编解码；不涉及密码哈希或身份认证逻辑。

/// 好友列表容量上限。
pub const MAX_FRIENDS: usize = 64;
/// 单个好友名称最大字符数。
pub const MAX_FRIEND_NAME_CHARS: usize = 32;
/// 单条备注最大字符数。
pub const MAX_FRIEND_NOTE_CHARS: usize = 64;

/// 好友条目。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FriendEntry {
    /// 好友玩家名（唯一，忽略大小写去重）。
    pub name: String,
    /// 可选本地备注。
    pub note: String,
    /// 当前是否在本局联机或局域网名单中在线。
    pub online: bool,
}

/// 房主临时邀请码的界面展示快照。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InviteView {
    /// `XXXX-XXXX` 格式的临时邀请码。
    pub code: String,
    /// 剩余有效秒数。
    pub remaining_secs: u64,
    /// 剩余可用次数。
    pub uses_left: u16,
}

/// 校验好友名：2–32 个无控制字符的可打印字符，且首尾无空白。
#[must_use]
pub fn valid_friend_name(raw: &str) -> bool {
    let trimmed = raw.trim();
    if trimmed != raw || trimmed.is_empty() {
        return false;
    }
    let len = trimmed.chars().count();
    (2..=MAX_FRIEND_NAME_CHARS).contains(&len)
        && trimmed
            .chars()
            .all(|c| !c.is_control() && c != '\t' && c != '\n' && c != '\r')
}

/// 清理备注中的控制字符并截断长度。
#[must_use]
pub fn clean_note(raw: &str) -> String {
    raw.chars()
        .filter(|c| !c.is_control())
        .take(MAX_FRIEND_NOTE_CHARS)
        .collect::<String>()
        .trim()
        .to_owned()
}

/// 有界本地好友列表。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FriendBook {
    entries: Vec<FriendEntry>,
}

impl FriendBook {
    /// 只读切片访问全部好友（在线好友排在前面，其次按名称升序）。
    #[must_use]
    pub fn entries(&self) -> &[FriendEntry] {
        &self.entries
    }

    /// 当前在线好友数与总好友数。
    #[must_use]
    pub fn counts(&self) -> (usize, usize) {
        let online = self.entries.iter().filter(|e| e.online).count();
        (online, self.entries.len())
    }

    /// 添加好友（忽略大小写去重）；超限或非法名称返回错误键。
    pub fn add(&mut self, raw_name: &str, raw_note: &str) -> Result<bool, &'static str> {
        let name = raw_name.trim();
        if !valid_friend_name(name) {
            return Err("ui.social.bad_name");
        }
        let note = clean_note(raw_note);
        if let Some(existing) = self
            .entries
            .iter_mut()
            .find(|e| e.name.eq_ignore_ascii_case(name))
        {
            if !note.is_empty() {
                existing.note = note;
            }
            return Ok(false);
        }
        if self.entries.len() >= MAX_FRIENDS {
            return Err("ui.social.full");
        }
        self.entries.push(FriendEntry {
            name: name.to_owned(),
            note,
            online: false,
        });
        self.sort();
        Ok(true)
    }

    /// 按名称（忽略大小写）移除好友，返回是否确实删除了一条记录。
    pub fn remove(&mut self, name: &str) -> bool {
        let before = self.entries.len();
        self.entries.retain(|e| !e.name.eq_ignore_ascii_case(name));
        self.entries.len() != before
    }

    /// 用当前在线玩家名单刷新在线状态，并将在线好友排在列表前方。
    pub fn sync_online(&mut self, online_names: &[String]) {
        for entry in &mut self.entries {
            entry.online = online_names
                .iter()
                .any(|n| !n.is_empty() && n.eq_ignore_ascii_case(&entry.name));
        }
        self.sort();
    }

    /// 序列化为简单制表符分隔文本（每行 `name\tnote`，自动剥离换行避免注入）。
    #[must_use]
    pub fn encode_text(&self) -> String {
        let mut out = String::new();
        for e in &self.entries {
            out.push_str(&e.name);
            if !e.note.is_empty() {
                out.push('\t');
                out.push_str(&e.note);
            }
            out.push('\n');
        }
        out
    }

    /// 从文本恢复好友列表，忽略坏行与控制字符并严格限制上限 [`MAX_FRIENDS`]。
    #[must_use]
    pub fn decode_text(raw: &str) -> Self {
        let mut book = Self::default();
        for line in raw.lines() {
            if book.entries.len() >= MAX_FRIENDS {
                break;
            }
            let (name, note) = match line.split_once('\t') {
                Some((n, t)) => (n, t),
                None => (line, ""),
            };
            let _ = book.add(name, note);
        }
        book
    }

    fn sort(&mut self) {
        self.entries.sort_by(|a, b| {
            b.online
                .cmp(&a.online)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn friend_book_dedups_syncs_online_caps_and_roundtrips() {
        let mut book = FriendBook::default();
        assert_eq!(book.add("a", ""), Err("ui.social.bad_name"));
        assert_eq!(book.add("bad\nname", ""), Err("ui.social.bad_name"));
        assert_eq!(book.add("Bob", "builder"), Ok(true));
        assert_eq!(book.add("bob", "miner"), Ok(false));
        assert_eq!(book.add("Alice", ""), Ok(true));
        assert_eq!(book.counts(), (0, 2));

        book.sync_online(&["BOB".to_owned()]);
        assert_eq!(book.counts(), (1, 2));
        assert_eq!(book.entries()[0].name, "Bob");
        assert!(book.entries()[0].online);
        assert_eq!(book.entries()[0].note, "miner");

        let encoded = book.encode_text();
        let mut decoded = FriendBook::decode_text(&encoded);
        assert_eq!(decoded.entries().len(), 2);
        assert!(decoded.remove("alice"));
        assert!(!decoded.remove("alice"));

        let mut full = FriendBook::default();
        for i in 0..MAX_FRIENDS {
            assert_eq!(full.add(&format!("p{i:02}"), ""), Ok(true));
        }
        assert_eq!(full.add("overflow", ""), Err("ui.social.full"));
    }
}
