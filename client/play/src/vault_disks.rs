//! 盘与盘架在单机里的每帧处理：退还盘与卡、右键插盘、区域封存盘和库网工具。

pub use mw_vault_host::{disk_stack, stack_disk, RackUse};

/// 物品巨库的现状；`name` 是指定的物品名称。单机和联机共用。
pub(crate) fn item_bulk_notice(
    layers: u32,
    name: Option<&str>,
    used: u64,
    cap: u64,
    void_overflow: bool,
) -> String {
    let (layers, used, cap) = (layers.to_string(), grouped(used), grouped(cap));
    let args = [
        ("layers", &*layers),
        ("used", &used),
        ("cap", &cap),
        ("name", name.unwrap_or("")),
    ];
    let Some(_) = name else {
        return crate::i18n::tr_args("play.vault.bulk_unset", &args);
    };
    let state = if void_overflow {
        crate::i18n::tr("play.vault.bulk_void_on")
    } else {
        crate::i18n::tr("play.vault.bulk_void_off")
    };
    format!(
        "{}{state}",
        crate::i18n::tr_args("play.vault.bulk_item", &args)
    )
}

/// 带千位分隔的数字。
fn grouped(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// 库存信号口现状的提示；`item` 是在看的物品名称。
pub(crate) fn signal_notice(item: Option<String>, target: u32, level: u8) -> String {
    let Some(item) = item else {
        return crate::i18n::tr("play.vault.signal_empty");
    };
    let (target, level) = (target.to_string(), level.to_string());
    let args = [("item", &*item), ("target", &target), ("level", &level)];
    crate::i18n::tr_args("play.vault.signal_shows", &args)
}
