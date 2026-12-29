//! 开放声音登记表与音效标识校验（从 `settings/audio.rs` 拆出以控制单文件规模）。

use super::audio::SoundChannel;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// 校验音效标识是否符合 `namespace:path` 规范。
fn is_valid_sound_id(id: &str) -> bool {
    let Some((ns, path)) = id.split_once(':') else {
        return false;
    };
    if ns.is_empty() || path.is_empty() || path.contains(':') {
        return false;
    }
    let ns_ok = ns
        .bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-'));
    if !ns_ok {
        return false;
    }
    let path_chars_ok = path.bytes().all(|b| {
        b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-' | b'.' | b'/')
    });
    if !path_chars_ok {
        return false;
    }
    path.split('/')
        .all(|seg| !seg.is_empty() && seg.split('.').all(|part| !part.is_empty()))
}

/// 一条已登记音效的元数据。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SoundDef {
    /// 命名空间音效 ID，如 `base:step.stone`。
    pub id: String,
    /// 所属混音通道。
    pub channel: SoundChannel,
    /// 同名音效的最短触发间隔（毫秒）。
    pub cooldown_ms: u32,
    /// 可选最大衰减距离；`None` 表示不分方位或全局音。
    pub max_distance: Option<f32>,
    /// 可选回退音效 ID，资源缺失时按链尝试。
    pub fallback_id: Option<String>,
}

/// 声音登记表。使用有序映射保证遍历结果确定。
#[derive(Clone, Debug, Default)]
pub struct SoundRegistry {
    defs: BTreeMap<String, SoundDef>,
}

impl SoundRegistry {
    /// 创建空的声音登记表。
    pub fn new() -> Self {
        Self::default()
    }

    /// 登记一条音效定义。
    ///
    /// 校验失败时会返回中文错误原因：非法 ID、重复 ID、非法距离或回退到自身。
    pub fn register(&mut self, def: SoundDef) -> Result<(), String> {
        if !is_valid_sound_id(&def.id) {
            return Err(crate::i18n::tr_args(
                "settings.audio.err.invalid_id",
                &[("id", &def.id)],
            ));
        }
        if self.defs.contains_key(&def.id) {
            return Err(crate::i18n::tr_args(
                "settings.audio.err.duplicate_id",
                &[("id", &def.id)],
            ));
        }
        if let Some(dist) = def.max_distance {
            if !dist.is_finite() || dist < 0.0 {
                let dist_s = dist.to_string();
                return Err(crate::i18n::tr_args(
                    "settings.audio.err.invalid_distance",
                    &[("id", &def.id), ("dist", &dist_s)],
                ));
            }
        }
        if let Some(ref fb) = def.fallback_id {
            if !is_valid_sound_id(fb) {
                return Err(crate::i18n::tr_args(
                    "settings.audio.err.invalid_fallback",
                    &[("id", &def.id), ("fb", fb)],
                ));
            }
            if fb == &def.id {
                return Err(crate::i18n::tr_args(
                    "settings.audio.err.self_fallback",
                    &[("id", &def.id)],
                ));
            }
        }
        self.defs.insert(def.id.clone(), def);
        Ok(())
    }

    /// 按 ID 查找音效定义。
    pub fn get(&self, id: &str) -> Option<&SoundDef> {
        self.defs.get(id)
    }

    /// 沿 `fallback_id` 解析回退链，自动防环避免死循环。
    pub fn resolve_chain<'a>(&'a self, id: &'a str) -> Vec<&'a SoundDef> {
        let mut chain = Vec::new();
        let mut visited = BTreeSet::new();
        let mut current = Some(id);
        while let Some(key) = current {
            if !visited.insert(key) {
                break;
            }
            let Some(def) = self.defs.get(key) else {
                break;
            };
            chain.push(def);
            current = def.fallback_id.as_deref();
        }
        chain
    }

    /// 已登记的音效数量。
    pub fn len(&self) -> usize {
        self.defs.len()
    }

    /// 登记表是否为空。
    pub fn is_empty(&self) -> bool {
        self.defs.is_empty()
    }
}
