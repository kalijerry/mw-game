//! 经本地服务器生成样板存档：建超平坦或景观新世界，布景后存档。
//! 命令行、功能试玩和本包测试共用。

use anyhow::Result;
use mw_network::authority::{
    create_world_with, AuthorityConfig, AuthorityGrants, AuthorityService, NewWorldSpec, Scene,
};
use mw_world::ChunkPos;
use std::path::Path;
use std::sync::Arc;

/// 打开 `dir` 里的世界。布景时没有玩家进服，房主身份只用来开服。
pub(crate) fn open(dir: &Path) -> Result<Arc<AuthorityService>> {
    let origin = [ChunkPos::new(0, 0, 0)].into();
    let grants = AuthorityGrants::for_owner(&[0; 32], "showcase", origin)?;
    AuthorityService::open(AuthorityConfig::from_saved(dir, grants))
}

/// 在开着的世界里做完 `work` 后存档并关掉。
pub(crate) fn finish<R: Send + 'static>(
    service: Arc<AuthorityService>,
    dir: &Path,
    work: impl FnOnce(&mut Scene<'_>) -> Result<R> + Send + 'static,
) -> Result<R> {
    let out = service
        .stage(work)
        .and_then(|r| service.save_at_boundary(dir).map(|()| r));
    service.close();
    out
}

/// 在 `dir` 按生成器预设 `preset` 建新世界，做完 `work` 后存档。
/// 存档里不带玩家位置、时刻和天气，打开的一方自己定。
pub fn create<R: Send + 'static>(
    dir: &Path,
    preset: &str,
    work: impl FnOnce(&mut Scene<'_>) -> Result<R> + Send + 'static,
) -> Result<R> {
    let spec = NewWorldSpec {
        preset: preset.into(),
        ..NewWorldSpec::new(1)
    };
    create_world_with(dir, &spec)?;
    finish(open(dir)?, dir, work)
}
