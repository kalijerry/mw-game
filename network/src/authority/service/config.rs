//! 实时权威服务的启动配置。

use super::super::grants::AuthorityGrants;
use crate::save_read::PublishOptions;
use mw_runtime::{MissingPackPolicy, PackManifest, ThreadMode};
use std::path::PathBuf;
use std::sync::Arc;

/// 实时权威服务的启动配置。
#[derive(Clone, Debug)]
pub struct AuthorityConfig {
    /// 世界存档目录路径。
    pub save_dir: PathBuf,
    /// 玩家票据与区块权限表。
    pub grants: AuthorityGrants,
    /// 初始发布场景修订号，须大于 `0`。
    pub initial_revision: u64,
    /// `World` 固定步长，单位毫秒。
    pub tick_ms: u32,
    /// 无种子联机远景的每玩家限额。
    pub far_limits: crate::far_stream::StreamLimits,
    /// 一致快照读盘选项（含停用模块列表）。
    pub publish: PublishOptions,
    /// 可选线程预算模式；为 `None` 时保持单线程（适合确定性测试）。
    pub thread_mode: Option<ThreadMode>,
    /// 回执字节预算，命令服务与场景同步服务共用。
    pub receipts: mw_session::LedgerConfig,
    /// 按玩家（`PlayerId`）跨传输共享的聊天与命令限流配置。
    pub rate_limits: mw_session::RateConfig,
    /// 显式模式下为本服启用的内容，自动模式下为可供恢复的已安装清单。
    pub packs: Vec<PackManifest>,
    /// 编译期装配的自定义玩法包，总是启用，内容接在内置包之后。
    pub server_packs: mw_packs::server::ServerPacks,
    /// 是否按存档的当前选择从已安装清单中装配。
    pub restore_packs: bool,
    /// 存档记录的玩法包在开服装配中缺失时的处理策略。
    pub missing_pack_policy: MissingPackPolicy,
    /// 分区生物的历史与固定版本暂存预算。
    pub wildlife: crate::authority::WildlifeLimits,
    /// 玩家停留满此时长（毫秒）后将 3×3×3 区块标记留存写盘；`0` 表示禁用。
    pub dwell_retain_ms: u64,
    /// 玩家背包使用的物品表。为 `None` 时用基础沙盒的内置物品。
    pub items: Option<Arc<mw_items::ItemRegistry>>,
    /// 已废弃：饮食规则已统一为双层饱食度与活动消耗，保留字段仅用于兼容旧配置。
    pub diet_level: mw_mod_diet::Intensity,
    /// 网页控制台设置；`None`（默认）不开任何端口。
    pub web: Option<crate::web::WebSetup>,
    /// 出生区常驻加载票的水平半径（区块，默认 `1`；设为 `0` 关闭出生区强制加载）。
    pub spawn_load_radius: u8,
    /// 交接日志自动回收、备份保护水位与分段上限配置。
    pub journal_retention: crate::authority::JournalRetentionConfig,
    /// 是否启用同服玩家造型分享转发（关闭时服务端不转发且不影响移动与装备）。
    pub wardrobe_enabled: bool,
}

impl AuthorityConfig {
    /// 恢复世界当前启用的玩法包。缺少必需包时默认拒开，已明确休眠的包仍保留。
    pub fn from_saved(save_dir: impl Into<PathBuf>, grants: AuthorityGrants) -> Self {
        Self {
            packs: mw_packs::builtin().manifests(),
            restore_packs: true,
            missing_pack_policy: MissingPackPolicy::Refuse,
            ..Self::new(save_dir, grants)
        }
    }

    /// 以存档目录与授权表构造默认配置（`tick_ms = 50`，修订号 `1`，纯底座空包清单）。
    pub fn new(save_dir: impl Into<PathBuf>, grants: AuthorityGrants) -> Self {
        Self {
            save_dir: save_dir.into(),
            grants,
            initial_revision: 1,
            tick_ms: 50,
            far_limits: Default::default(),
            publish: PublishOptions::default(),
            thread_mode: None,
            receipts: mw_session::LedgerConfig::default(),
            rate_limits: mw_session::RateConfig::default(),
            packs: Vec::new(),
            server_packs: Default::default(),
            restore_packs: false,
            missing_pack_policy: MissingPackPolicy::KeepDormant,
            wildlife: Default::default(),
            dwell_retain_ms: mw_world::DEFAULT_DWELL_MS,
            items: None,
            diet_level: mw_mod_diet::Intensity::Standard,
            web: None,
            spawn_load_radius: mw_world::DEFAULT_SPAWN_LOAD_RADIUS,
            journal_retention: Default::default(),
            wardrobe_enabled: true,
        }
    }
}
