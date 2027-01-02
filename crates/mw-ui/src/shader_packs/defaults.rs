//! 宿主还没给内容时显示什么：随游戏附带的包，加上设置里记着但找不到的那一个。

use super::{Availability, PackRow, PackStatus, ShaderPackView};
use crate::i18n::tr;
use crate::settings::picture::BUILTIN_PACK;
use crate::settings::Settings;

pub(super) fn view(s: &Settings) -> ShaderPackView {
    let missing = s.shader_pack != BUILTIN_PACK;
    let mut packs = vec![PackRow {
        key: BUILTIN_PACK.to_owned(),
        name: tr("shaderpack.builtin.name"),
        version: String::new(),
        source: tr("shaderpack.builtin.source"),
        status: if missing {
            PackStatus::Ready
        } else {
            PackStatus::InUse
        },
        builtin: true,
        effects: Vec::new(),
        libraries: Vec::new(),
        diagnostics: Vec::new(),
    }];
    if missing {
        packs.push(PackRow {
            key: s.shader_pack.clone(),
            name: s.shader_pack.clone(),
            version: String::new(),
            source: String::new(),
            status: PackStatus::Missing,
            builtin: false,
            effects: Vec::new(),
            libraries: Vec::new(),
            diagnostics: Vec::new(),
        });
    }
    ShaderPackView {
        backend: s.active_backend.clone().unwrap_or_default(),
        // 桌面端目前只加载随游戏附带的包。
        in_use: Some(BUILTIN_PACK.to_owned()),
        basic_only: false,
        packs,
        import: Availability::Unavailable(tr("shaderpack.no_host")),
    }
}
