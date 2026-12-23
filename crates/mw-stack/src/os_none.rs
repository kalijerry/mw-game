//! 不支持的平台：抓到空栈。

use std::path::PathBuf;

pub(crate) fn frames(_max: usize) -> Vec<usize> {
    Vec::new()
}

pub(crate) fn module_of(_address: usize) -> Option<(usize, PathBuf)> {
    None
}
