//! `/give` 参数中的冒险模式白名单标签（`can_destroy=...` / `can_place_on=...`）解析。

use anyhow::{bail, ensure, Result};
use mw_items::access_tags::{encode_allowlist, CAN_DESTROY_KEY, CAN_PLACE_ON_KEY};

/// `/give` 尾部解析结果：可选铭刻字节与白名单标签键值列表。
pub(in crate::authority) type GiveExtras = (Option<Vec<u8>>, Vec<(String, Vec<u8>)>);

/// 解析 `/give <item> <count> [extras...]` 的尾部选项为铭刻字节与白名单键值列表。
pub(in crate::authority) fn parse_give_extras(args: &[&str]) -> Result<GiveExtras> {
    let mut ench_data = mw_items::enchant::EnchantData::default();
    let mut access = Vec::new();
    let mut saw_destroy = false;
    let mut saw_place = false;
    for arg in args {
        if let Some((key, raw)) = arg.split_once('=') {
            let lower = key.to_ascii_lowercase();
            let (tag_key, seen) = match lower.as_str() {
                "can_destroy" | "candestroy" => (CAN_DESTROY_KEY, &mut saw_destroy),
                "can_place_on" | "canplaceon" => (CAN_PLACE_ON_KEY, &mut saw_place),
                _ => bail!("unknown give tag: {key}"),
            };
            ensure!(!*seen, "duplicate give tag: {key}");
            *seen = true;
            let blocks: Vec<&str> = raw.split(',').collect();
            ensure!(
                !raw.is_empty() && !blocks.iter().any(|b| b.trim().is_empty()),
                "invalid block list for {key}"
            );
            let encoded = encode_allowlist(&blocks).map_err(anyhow::Error::msg)?;
            access.push((tag_key.to_owned(), encoded));
        } else {
            let Some((id, level)) = arg.split_once(':') else {
                bail!("expected enchant:level or can_destroy=/can_place_on=");
            };
            ench_data
                .entries
                .push(mw_items::enchant::EnchantEntry::new(id, level.parse()?));
        }
    }
    let ench = if ench_data.entries.is_empty() {
        None
    } else {
        ench_data.sort_entries();
        Some(mw_items::enchant::encode_ench(&ench_data)?)
    };
    Ok((ench, access))
}

/// 校验 `/spectatetp <player|#id>` 参数。
pub(in crate::authority) fn parse_spectatetp(args: &[&str]) -> Result<super::ServerCommand> {
    let &[target] = args else {
        bail!("usage: /spectatetp <player|#id>");
    };
    ensure!(
        !target.is_empty() && target.len() <= 64,
        "invalid spectator teleport target"
    );
    Ok(super::ServerCommand::SpectateTp {
        target: target.to_owned(),
    })
}
