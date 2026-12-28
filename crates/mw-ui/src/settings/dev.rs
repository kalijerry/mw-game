//! 开发者工具的默认开关。

/// 开发者工具默认开不开。`build` 是编译时注入的构建标记：正式版是 `v` 开头的版本标签，
/// 默认关；滚动版、实验版和本机编的开发版默认开。手机版没有调试器，默认关。
pub fn dev_tools_default(build: Option<&str>) -> bool {
    !cfg!(target_os = "android") && !build.is_some_and(|b| b.starts_with('v'))
}
