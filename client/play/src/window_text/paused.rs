//! 暂停原因的文字：按原因编码翻译，电压不符时带上档位。

use mw_factory_host::PowerFeed;

/// 停摆原因的文字，`reason` 是 [`mw_factory_host::MachineWindow::reason`] 的编码。
pub(super) fn text(reason: u8, spec: &str, feed: PowerFeed) -> String {
    if reason == mw_factory_host::WEAK_CABLE_WAIT {
        return weak_cable_text(spec);
    }
    let volts = matches!(reason, 1 | 2).then(|| voltage_text(reason, spec));
    let named = feed_key(reason, feed).map(crate::i18n::tr);
    volts
        .flatten()
        .or(named)
        .unwrap_or_else(|| plain_text(reason))
}

/// 靠传动或什么都没接的机器，缺动力时不说“供电”。
fn feed_key(reason: u8, feed: PowerFeed) -> Option<&'static str> {
    match (feed, reason) {
        (PowerFeed::Drive, 3) => Some("play.factory.wait.no_drive"),
        (PowerFeed::Drive, 4) => Some("play.factory.wait.drive_short"),
        (PowerFeed::Loose, 3) => Some("play.factory.wait.no_motive"),
        _ => None,
    }
}

/// 电缆档位太低：`spec` 是“要几档:现在几档”。机器和发电机两张卡片共用。
pub(super) fn weak_cable_text(spec: &str) -> String {
    let (need, have) = spec.split_once(':').unwrap_or((spec, ""));
    crate::i18n::tr_args(
        "play.factory.wait.weak_cable",
        &[("need", need), ("have", have)],
    )
}

fn plain_text(reason: u8) -> String {
    let key = match reason {
        1 => "play.factory.wait.overvoltage",
        2 => "play.factory.wait.tier",
        3 => "play.factory.wait.no_supply",
        4 => "play.factory.wait.short",
        5 => "play.factory.wait.port_limit",
        6 => "play.factory.wait.overload",
        7 => "play.factory.wait.remote_full",
        8 => "play.factory.wait.terminal_full",
        9 => "play.factory.wait.drive_away",
        mw_factory_host::HAND_SIEVE => "play.factory.wait.hand_sieve",
        _ => "play.factory.wait.none",
    };
    crate::i18n::tr(key)
}

/// 电压不符：`spec` 是“最低:最高:现在接的”档位，写明要几档、接的几档。
fn voltage_text(reason: u8, spec: &str) -> Option<String> {
    let mut tiers = spec.split(':').map(|n| n.parse::<u8>().ok());
    let (min, max, have) = (tiers.next()??, tiers.next()??, tiers.next()??);
    let (key, need) = match reason {
        1 => ("play.factory.wait.overvoltage_need", max.to_string()),
        _ if min == 0 || min >= max => ("play.factory.wait.tier_need", max.to_string()),
        _ => ("play.factory.wait.tier_need", format!("{min}–{max}")),
    };
    let have = have.to_string();
    Some(crate::i18n::tr_args(
        key,
        &[("need", &need), ("have", &have)],
    ))
}
