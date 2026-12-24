//! 界面可读目录与联机局玩法状态的边界。远程局不建立本地模拟（LocalWorld）、阶段调度或可写命令表，状态由服务端同步。
use crate::{base_state::BaseState, pack::PackConfig, production::PlayState};
use mw_world::Registry;

/// 远程局的玩法状态容器：只放目录和可读状态，本机不推进。
pub(crate) struct Host(Box<PlayState>);

impl Host {
    pub(crate) fn remote(registry: &Registry, config: PackConfig) -> Result<Self, String> {
        let (items, recipes) = crate::registry_setup::build_remote_catalog(
            config.enable_factory,
            config.enable_vault,
            &config.packs,
        )
        .map_err(|e| format!("物品表：{e:?}"))?;
        Ok(Self(Box::new(PlayState {
            base: BaseState::open(registry, items, recipes),
            actions: Default::default(),
            #[cfg(feature = "factory")]
            factory: None,
            settled: Default::default(),
            #[cfg(feature = "vault")]
            vault: None,
            packs: config.packs,
            #[cfg(feature = "factory")]
            models: crate::plates::Models::open_remote(registry),
        })))
    }
    pub fn state(&self) -> &PlayState {
        &self.0
    }
    /// 测试用：直接取远程局的玩法状态。
    #[cfg(test)]
    pub(crate) fn state_mut(&mut self) -> &mut PlayState {
        &mut self.0
    }
    /// 远程局的整体模型登记表；没有整板外观的注册表没有。
    #[cfg(feature = "factory")]
    pub(crate) fn remote_models(&mut self) -> Option<&mut crate::plates::Models> {
        self.0.models.as_mut()
    }
    /// 远程局没有本地时钟，恒为 0。
    pub fn now_ms(&self) -> u64 {
        0
    }
    /// 远程局没有可写的本地玩法状态，恒为 `None`；调用方按缺省路径处理。
    pub fn edit(&mut self, _id: &str) -> Option<&mut PlayState> {
        None
    }
    /// 远程局不记本地修订号。
    pub fn revision(&self, _id: &str) -> Option<u64> {
        None
    }
    /// 远程局没有本地模块可列，恒为空。
    pub fn enabled_modules(&self) -> Vec<String> {
        Vec::new()
    }
    /// 远程局没有本地时钟余量，恒为 0。
    pub fn remainder_ns(&self) -> u32 {
        0
    }
    pub fn set_remainder_ns(&mut self, _ns: u32) -> bool {
        false
    }
}
