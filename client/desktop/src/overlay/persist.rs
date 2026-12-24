//! 作弊开关的读取：作弊开关是世界目录下的侧车文件，没有世界目录时为关。
//!
//! 地图文件见 `map_store`。个人路标在存档的路标域（见 `points_io`），各维度的路标按维度标识分开。

use std::path::Path;

/// `slug` 是否主维度的 `FileSlug`。
pub(super) fn is_main(slug: &str) -> bool {
    slug == mw_play::main_dimension_slug()
}

/// 世界的作弊开关，文件格式归本地宿主管。
pub fn load_cheats(world: Option<&Path>) -> bool {
    world.is_some_and(mw_local_host::load_cheats)
}
