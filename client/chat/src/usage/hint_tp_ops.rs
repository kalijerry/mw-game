//! 从 `usage` 拆出：`hint_tp`、`hint_time`、`hint_waypoint` 等。

use super::*;

pub(super) fn hint_tp(spec: &'static Spec, args: &[Span<'_>], idx: usize) -> ArgHint {
    let preset = |w: &str| w.eq_ignore_ascii_case("spawn") || w.eq_ignore_ascii_case("home");
    let has_target = args.first().is_some_and(|s| {
        let named = args.len() > 1 && crate::parse::coord(s.text).is_none() && !preset(s.text);
        s.text.starts_with('@') || named
    });
    if has_target && idx == 0 {
        return hint_one(spec.usage, &meta::TP_TARGET);
    }
    let offset = usize::from(has_target);
    let rest = &args[offset..];
    let rel_idx = idx.saturating_sub(offset);
    let Some(first) = rest.first() else {
        return hint_ambiguous(spec.usage, spec.help);
    };
    let lower = first.text.to_lowercase();
    if lower == "spawn" {
        let usage = if has_target {
            "/tp [player] spawn"
        } else {
            "/tp spawn"
        };
        return hint_params(usage, meta::TP_SPAWN, rel_idx);
    }
    if lower == "home" {
        let usage = if has_target {
            "/tp [player] home"
        } else {
            "/tp home"
        };
        return hint_params(usage, meta::TP_HOME, rel_idx);
    }
    if crate::parse::coord(first.text).is_some() {
        let usage = if has_target {
            "/tp [player] <x> <y> <z>"
        } else {
            "/tp <x> <y> <z>"
        };
        return hint_params(usage, meta::TP_COORDS, rel_idx);
    }
    if rest.len() == 1
        && rel_idx == 0
        && ("spawn".starts_with(&lower) || "home".starts_with(&lower))
    {
        return hint_ambiguous(spec.usage, spec.help);
    }
    let usage = if has_target {
        "/tp [player] <waypoint>"
    } else {
        "/tp <waypoint>"
    };
    hint_params(usage, meta::TP_WAYPOINT, rel_idx)
}

pub(super) fn hint_time(spec: &'static Spec, args: &[Span<'_>], idx: usize) -> ArgHint {
    let Some(sub) = args.first() else {
        return hint_ambiguous(spec.usage, spec.help);
    };
    match sub.text.to_lowercase().as_str() {
        "set" => hint_params("/time set <time>", meta::TIME_SET, idx),
        "add" => hint_params("/time add <hours>", meta::TIME_ADD, idx),
        "query" => hint_params("/time query", meta::TIME_QUERY, idx),
        "stop" => hint_params("/time stop", meta::TIME_STOP, idx),
        "start" => hint_params("/time start", meta::TIME_START, idx),
        _ => hint_ambiguous(spec.usage, spec.help),
    }
}

pub(super) fn hint_waypoint(spec: &'static Spec, args: &[Span<'_>], idx: usize) -> ArgHint {
    let Some(sub) = args.first() else {
        return hint_ambiguous(spec.usage, spec.help);
    };
    match sub.text.to_lowercase().as_str() {
        "add" => hint_params("/waypoint add <name>", meta::WP_ADD, idx),
        "remove" | "rm" | "del" => hint_params("/waypoint remove <name>", meta::WP_REMOVE, idx),
        "list" => hint_params("/waypoint list", meta::WP_LIST, idx),
        _ => hint_ambiguous(spec.usage, spec.help),
    }
}

pub(super) fn hint_forceload(spec: &'static Spec, args: &[Span<'_>], idx: usize) -> ArgHint {
    const RM_ANY: &str = "/forceload remove [all|id|cx cy cz]";
    const ADD_OPT: &str = "/forceload add [cx cy cz] [rh] [rv]";
    const ADD_AT: &str = "/forceload add <cx> <cy> <cz> [rh] [rv]";
    let Some(sub) = args.first() else {
        return hint_ambiguous(spec.usage, spec.help);
    };
    match sub.text.to_lowercase().as_str() {
        "list" => hint_params("/forceload list", meta::FL_LIST, idx),
        "query" => hint_params("/forceload query [cx] [cy] [cz]", meta::FL_QUERY, idx),
        "remove" => {
            let is_all = args
                .get(1)
                .is_some_and(|s| s.text.eq_ignore_ascii_case("all"));
            if is_all {
                hint_params("/forceload remove all", meta::FL_REMOVE_ALL, idx)
            } else if args.len() >= 3 || idx >= 2 {
                hint_params("/forceload remove <cx> <cy> <cz>", meta::FL_REMOVE_AT, idx)
            } else {
                hint_params(RM_ANY, meta::FL_REMOVE_ANY, idx)
            }
        }
        "add" if args.len() >= 4 => hint_params(ADD_AT, meta::FL_ADD_AT, idx),
        "add" if idx == 0 => hint_one(ADD_OPT, &meta::FL_ADD_SUB),
        "add" => hint_ambiguous(ADD_OPT, meta::FORCELOAD_ADD_KEY),
        _ => hint_ambiguous(spec.usage, spec.help),
    }
}
