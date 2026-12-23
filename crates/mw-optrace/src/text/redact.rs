//! 默认脱敏：玩家名换成 `p1`、`p2`，地址写 `<addr>`，用户目录写 `<HOME>`，长十六进制串写 `<secret>`。

/// 要替掉哪些名字和目录。
#[derive(Clone, Debug, Default)]
pub struct Redactor {
    /// 玩家名，按出现顺序换成 `p1`、`p2`。
    pub players: Vec<String>,
    /// 用户目录。
    pub homes: Vec<String>,
}

impl Redactor {
    /// 用本机环境里的用户目录。
    pub fn local(players: Vec<String>) -> Self {
        let homes = ["HOME", "USERPROFILE"]
            .into_iter()
            .filter_map(|k| std::env::var(k).ok())
            .filter(|v| v.len() > 1)
            .collect();
        Self { players, homes }
    }

    /// 处理一个字段值。
    pub fn apply(&self, value: &str) -> String {
        let mut out = value.to_owned();
        for home in &self.homes {
            out = out.replace(home, "<HOME>");
        }
        let mut done = String::with_capacity(out.len());
        let part = |c: char| c.is_alphanumeric() || "._:[]-".contains(c);
        let mut rest = out.as_str();
        while !rest.is_empty() {
            let end = rest.find(|c| !part(c)).unwrap_or(rest.len());
            if end == 0 {
                let c = rest.chars().next().unwrap_or(' ');
                done.push(c);
                rest = &rest[c.len_utf8()..];
                continue;
            }
            done.push_str(&self.word(&rest[..end]));
            rest = &rest[end..];
        }
        done
    }

    fn word(&self, word: &str) -> String {
        if let Some(i) = self.players.iter().position(|p| p == word) {
            format!("p{}", i + 1)
        } else if is_address(word) {
            "<addr>".to_owned()
        } else if word.len() >= 32 && word.bytes().all(|b| b.is_ascii_hexdigit()) {
            "<secret>".to_owned()
        } else {
            word.to_owned()
        }
    }
}

/// IPv4（可带端口）、IPv6（可带方括号和端口），或 `主机名.后缀:端口`。
fn is_address(word: &str) -> bool {
    use std::net::{IpAddr, SocketAddr};
    let word = word.trim_end_matches(['.', ':']);
    if word.parse::<IpAddr>().is_ok() || word.parse::<SocketAddr>().is_ok() {
        return true;
    }
    word.rsplit_once(':').is_some_and(|(host, port)| {
        let suffix = host.rsplit_once('.').map(|(_, s)| s);
        port.parse::<u16>().is_ok()
            && suffix.is_some_and(|s| s.len() >= 2 && s.bytes().all(|b| b.is_ascii_alphabetic()))
    })
}
