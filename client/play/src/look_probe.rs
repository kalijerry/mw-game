//! 探矿钻的准星行：探到多深、有哪些矿石、矿根是哪种矿。

use crate::look_extra::LookLine;
use mw_factory_host::ProbeCard;
use mw_items::ItemRegistry;

pub(crate) fn probe_lines(p: &ProbeCard, items: &ItemRegistry) -> Vec<LookLine> {
    let line = |key: &str, args: &[(&str, &str)]| LookLine::brief(crate::i18n::tr_args(key, args));
    if !p.driven {
        return vec![line("play.probe.idle", &[])];
    }
    let list: Vec<String> = p
        .ores
        .iter()
        .map(|(key, n)| format!("{} {n}", crate::look_factory::item_name(items, key)))
        .collect();
    let mut rows = vec![line(
        "play.probe.depth",
        &[("depth", &p.layers.to_string())],
    )];
    rows.push(if list.is_empty() {
        line("play.probe.none", &[])
    } else {
        line("play.probe.ores", &[("list", &list.join(" · "))])
    });
    let layer = p.root.to_string();
    rows.extend(match (p.root, p.root_ore.as_str()) {
        // 一点矿都没有时上一行已经说了。
        (0, _) if p.ores.is_empty() => None,
        (0, _) => Some(line("play.probe.no_root", &[])),
        (_, "") => Some(line("play.probe.root", &[("layer", &layer)])),
        (_, key) => {
            let ore = crate::look_factory::item_name(items, key);
            let args = [("layer", layer.as_str()), ("ore", ore.as_str())];
            Some(line("play.probe.root_of", &args))
        }
    });
    if p.root_gold {
        rows.push(line("play.probe.gold", &[]));
    }
    rows
}
