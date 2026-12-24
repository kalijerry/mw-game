//! 合并样本。停止时才把地址换成“模块＋偏移”，采样途中不读程序文件。

use mw_stack::{ModuleTable, Profile, Sample};
use std::collections::HashMap;
use std::time::Duration;

/// 不同调用栈的上限；满了以后只给已有的栈计数。
const MAX_STACKS: usize = 50_000;

#[derive(Default)]
pub(crate) struct Store {
    threads: Vec<(u64, String)>,
    stacks: HashMap<(usize, Vec<usize>), u64>,
}

impl Store {
    pub(crate) fn add(&mut self, id: u64, name: &dyn Fn() -> String, frames: &[usize]) {
        if frames.is_empty() {
            return;
        }
        let thread = self
            .threads
            .iter()
            .position(|(known, _)| *known == id)
            .unwrap_or_else(|| {
                self.threads.push((id, name()));
                self.threads.len() - 1
            });
        let key = (thread, frames.to_vec());
        if let Some(count) = self.stacks.get_mut(&key) {
            *count += 1;
        } else if self.stacks.len() < MAX_STACKS {
            self.stacks.insert(key, 1);
        }
    }

    pub(crate) fn finish(self, build: String, hz: u32, elapsed: Duration) -> Profile {
        let mut table = ModuleTable::default();
        let mut samples: Vec<Sample> = self
            .stacks
            .into_iter()
            .map(|((thread, frames), count)| Sample {
                thread,
                count,
                frames: frames.into_iter().map(|a| table.locate(a)).collect(),
            })
            .collect();
        samples.sort_by(|a, b| b.count.cmp(&a.count).then(a.thread.cmp(&b.thread)));
        Profile {
            build,
            os: std::env::consts::OS.into(),
            hz,
            duration_ms: elapsed.as_millis() as u64,
            threads: self.threads.into_iter().map(|(_, name)| name).collect(),
            modules: table.into_modules(),
            samples,
        }
    }
}
