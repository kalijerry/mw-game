//! 探矿钻的准星行：探到多深、有哪些金属矿、有没有矿根。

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
    rows.push(if p.root == 0 {
        line("play.probe.no_root", &[])
    } else {
        line("play.probe.root", &[("layer", &p.root.to_string())])
    });
    rows
}
