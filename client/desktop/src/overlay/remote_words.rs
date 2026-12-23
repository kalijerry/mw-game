//! 服务端指令回执里还没有结构化的几条原话，换成本机语言。
//!
//! 结构化的结果走 `mw_chat::Done`（见 `remote_done`）；这里只认固定开头，认不出的原样返回。

use mw_ui::i18n::{item_name, tr, tr_args};

/// 换成本机语言；不认识的原话返回 `None`。
pub(crate) fn server_words(message: &str) -> Option<String> {
    refusal(message).or_else(|| report(message))
}

/// 拒绝原因：可能裹在别的错误文字里，按包含匹配。
fn refusal(message: &str) -> Option<String> {
    [
        ("unsafe or unauthorized destination", "desk.net.tp_unsafe"),
        ("teleport coordinates out of range", "desk.net.tp_range"),
        ("player has not joined", "desk.net.not_joined"),
        ("no such waypoint", "desk.net.no_waypoint"),
    ]
    .iter()
    .find(|(said, _)| message.contains(said))
    .map(|(_, key)| tr(key))
}

fn report(message: &str) -> Option<String> {
    if let Some(rest) = message.strip_prefix("teleported to ") {
        let words: Vec<&str> = rest.split(' ').collect();
        return Some(match words.as_slice() {
            [x, y, z] if words.iter().all(|w| w.parse::<f64>().is_ok()) => {
                tr_args("desk.exec.tp_ok", &[("x", x), ("y", y), ("z", z)])
            }
            _ => tr("desk.net.teleported"),
        });
    }
    if let Some(rest) = message.strip_prefix("gave ") {
        let (item, count) = rest.rsplit_once(" x")?;
        count.parse::<u32>().ok()?;
        let key = item.strip_prefix("base:").unwrap_or(item);
        let name = item_name(key, item);
        return Some(tr_args(
            "desk.exec.give_ok",
            &[("got", count), ("name", &name)],
        ));
    }
    if let Some(rest) = message.strip_prefix("time now ") {
        let hours: f64 = rest.strip_suffix('h')?.parse().ok()?;
        let minutes = (hours * 60.0).round() as u64 % (24 * 60);
        let time = format!("{:02}:{:02}", minutes / 60, minutes % 60);
        return Some(tr_args("desk.exec.time_now", &[("time", &time)]));
    }
    if let Some(id) = message.strip_prefix("weather set to ") {
        return Some(tr_args("desk.exec.weather_set", &[("weather", id)]));
    }
    if let Some(id) = message.strip_prefix("switched to ") {
        return Some(tr_args("desk.exec.dim_moved", &[("id", id)]));
    }
    if let Some(list) = message.strip_prefix("dimensions: ") {
        return Some(tr_args("desk.net.dim_list", &[("list", list)]));
    }
    (message == "killed" || message.starts_with("killed, ")).then(|| tr("desk.net.killed"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn server_replies_are_reworded() {
        for said in [
            "teleported to 1.00 2.00 3.00",
            "teleported to home",
            "gave base:stone x16",
            "time now 8.00h",
            "weather set to base:rain",
            "switched to base:far",
            "dimensions: base:main base:far",
            "killed, death 1 relic -1 73 -1 moved 16",
            "unsafe or unauthorized destination",
            "player has not joined",
        ] {
            let words = server_words(said);
            assert!(words.is_some_and(|w| w != said), "{said}");
        }
        assert_eq!(server_words("Welcome aboard"), None);
        assert_eq!(server_words("gave up"), None);
    }
}
