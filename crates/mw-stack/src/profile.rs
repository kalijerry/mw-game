//! 采样结果 `mwprof/1`：模块表加“线程、次数、各帧”。写与读放在一处。
//!
//! 第一帧是采样时正在执行的指令地址，其余是返回地址。

use crate::report::{Frame, Module};
use std::fmt::Write as _;

/// 同一线程上相同的调用栈合并成一条。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sample {
    /// 在 [`Profile::threads`] 里的下标。
    pub thread: usize,
    /// 采到的次数。
    pub count: u64,
    /// 调用栈，最内层在前。
    pub frames: Vec<Frame>,
}

/// 一次采样。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Profile {
    /// 构建标记；本地编译为空。
    pub build: String,
    /// 操作系统。
    pub os: String,
    /// 每秒采样次数。
    pub hz: u32,
    /// 采样持续的毫秒数。
    pub duration_ms: u64,
    /// 线程名。
    pub threads: Vec<String>,
    /// 出现过的模块。
    pub modules: Vec<Module>,
    /// 合并后的样本。
    pub samples: Vec<Sample>,
}

impl Profile {
    /// 样本总次数。
    pub fn total(&self) -> u64 {
        self.samples.iter().map(|s| s.count).sum()
    }

    /// 写成文本。
    pub fn encode(&self) -> String {
        let mut out = String::from("mwprof/1\n");
        let clean = |s: &str| s.replace(['\r', '\n'], " ");
        let _ = writeln!(out, "build {}", clean(&self.build));
        let _ = writeln!(out, "os {}", clean(&self.os));
        let _ = writeln!(out, "hz {}", self.hz);
        let _ = writeln!(out, "duration_ms {}", self.duration_ms);
        for name in &self.threads {
            let _ = writeln!(out, "thread {}", clean(name));
        }
        for module in &self.modules {
            let id = module.id.as_deref().unwrap_or("-");
            let _ = writeln!(out, "module {id} {}", clean(&module.name));
        }
        for sample in &self.samples {
            let _ = write!(out, "stack {} {}", sample.thread, sample.count);
            for frame in &sample.frames {
                match frame.module {
                    Some(m) => {
                        let _ = write!(out, " {m}:{:x}", frame.offset);
                    }
                    None => {
                        let _ = write!(out, " -:{:x}", frame.offset);
                    }
                }
            }
            out.push('\n');
        }
        out
    }

    /// 读回文本；首行不对时返回 `None`，认不出的行跳过。
    pub fn parse(text: &str) -> Option<Profile> {
        let mut lines = text.lines();
        if lines.next()? != "mwprof/1" {
            return None;
        }
        let mut out = Profile::default();
        for line in lines {
            let (key, rest) = line.split_once(' ').unwrap_or((line, ""));
            match key {
                "build" => out.build = rest.into(),
                "os" => out.os = rest.into(),
                "hz" => out.hz = rest.parse().unwrap_or(0),
                "duration_ms" => out.duration_ms = rest.parse().unwrap_or(0),
                "thread" => out.threads.push(rest.into()),
                "module" => {
                    let (id, name) = rest.split_once(' ').unwrap_or((rest, ""));
                    out.modules.push(Module {
                        name: name.into(),
                        id: (id != "-").then(|| id.into()),
                    });
                }
                "stack" => out.samples.extend(sample(rest, &out)),
                _ => {}
            }
        }
        Some(out)
    }
}

fn sample(rest: &str, profile: &Profile) -> Option<Sample> {
    let mut parts = rest.split(' ');
    let thread = parts.next()?.parse().ok()?;
    let count = parts.next()?.parse().ok()?;
    let frames = parts
        .filter_map(|p| {
            let (module, offset) = p.split_once(':')?;
            Some(Frame {
                module: module.parse().ok().filter(|m| *m < profile.modules.len()),
                offset: u64::from_str_radix(offset, 16).ok()?,
            })
        })
        .collect();
    (thread < profile.threads.len()).then_some(Sample {
        thread,
        count,
        frames,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips() {
        let profile = Profile {
            build: "b".into(),
            os: "linux".into(),
            hz: 200,
            duration_ms: 1000,
            threads: vec!["main thread".into()],
            modules: vec![Module {
                name: "mw game".into(),
                id: None,
            }],
            samples: vec![Sample {
                thread: 0,
                count: 3,
                frames: vec![
                    Frame {
                        module: Some(0),
                        offset: 0x10,
                    },
                    Frame {
                        module: None,
                        offset: 0x7f,
                    },
                ],
            }],
        };
        assert_eq!(Profile::parse(&profile.encode()), Some(profile));
        assert_eq!(Profile::parse("x"), None);
    }
}
