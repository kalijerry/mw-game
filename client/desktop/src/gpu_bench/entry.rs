//! 报告里除画面耗时以外的两块：进世界分段耗时，和这台机器的硬件。
//!
//! 只记硬件与系统版本，不记用户名、主机名和任何路径；结果只写在本机，不上传。

use mw_telemetry::SystemInfo;
use serde_json::{json, Value};
use std::fmt::Write;
use std::time::Duration;

/// 进世界各段耗时。测速进程是新开的，量到的是第一次进世界。
pub(super) struct Entry {
    /// 新建世界并连上。
    pub world: Duration,
    /// 读材质贴图。
    pub tiles: Duration,
    /// 上传贴图、编译管线并装上。
    pub renderer: Duration,
    /// 出生点周围的区块全部装好。
    pub chunks: Duration,
    /// 装配用的光影档位。
    pub tier: &'static str,
    /// 玩家选的材质精度；包自己决定时为空。
    pub pack_size: Option<u32>,
}

fn seconds(d: Duration) -> f64 {
    (d.as_secs_f64() * 100.).round() / 100.
}

impl Entry {
    fn parts(&self) -> [(&'static str, &'static str, Duration); 4] {
        [
            ("world_s", "建世界并连接", self.world),
            ("tiles_s", "读贴图", self.tiles),
            ("renderer_s", "装渲染器", self.renderer),
            ("chunks_s", "首批区块", self.chunks),
        ]
    }

    fn total(&self) -> Duration {
        self.parts().iter().map(|p| p.2).sum()
    }

    pub(super) fn to_json(&self) -> Value {
        let mut out = serde_json::Map::new();
        for (key, _, d) in self.parts() {
            out.insert(key.to_owned(), json!(seconds(d)));
        }
        out.insert("total_s".to_owned(), json!(seconds(self.total())));
        out.insert("tier".to_owned(), json!(self.tier));
        out.insert("pack_size".to_owned(), json!(self.pack_size));
        Value::Object(out)
    }

    pub(super) fn markdown(&self, out: &mut String) {
        let _ = write!(out, "\n## 进世界\n\n光影 {}", self.tier);
        if let Some(size) = self.pack_size {
            let _ = write!(out, "，材质 {size}");
        }
        let _ = writeln!(out, "。合计 {:.2} 秒：", seconds(self.total()));
        out.push('\n');
        for (_, name, d) in self.parts() {
            let _ = writeln!(out, "- {name} {:.2} 秒", seconds(d));
        }
        out.push_str("\n各段是依次量的，游戏里有一部分并行，合计只用来前后对比。显卡驱动自己缓存着色器，同一台机器第二次跑会快一些。\n");
    }
}

/// 处理器、内存和系统版本。
pub(super) struct Machine(SystemInfo);

impl Machine {
    pub(super) fn collect() -> Self {
        Self(SystemInfo::collect())
    }

    fn memory_gb(&self) -> Option<u64> {
        self.0.mem_total_kb.map(|kb| (kb + (1 << 19)) >> 20)
    }

    pub(super) fn to_json(&self) -> Value {
        json!({
            "os": self.0.os, "os_version": self.0.os_version, "arch": self.0.arch,
            "cpu": self.0.cpu_model, "threads": self.0.cpu_logical, "memory_gb": self.memory_gb(),
        })
    }

    pub(super) fn markdown(&self, out: &mut String) {
        let s = &self.0;
        let _ = write!(
            out,
            "\n处理器 `{}`（{} 线程），系统 {} {}",
            s.cpu_model, s.cpu_logical, s.os, s.os_version
        );
        if let Some(gb) = self.memory_gb() {
            let _ = write!(out, "，内存 {gb} GB");
        }
        out.push_str("。\n");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entry_totals_the_four_parts() {
        let ms = Duration::from_millis;
        let entry = Entry {
            world: ms(100),
            tiles: ms(2000),
            renderer: ms(3000),
            chunks: ms(400),
            tier: "top",
            pack_size: Some(256),
        };
        assert_eq!(entry.to_json()["total_s"], 5.5);
        let mut text = String::new();
        entry.markdown(&mut text);
        assert!(text.contains("合计 5.50 秒") && text.contains("材质 256"));
    }

    #[test]
    fn machine_holds_only_hardware_fields() {
        let json = Machine::collect().to_json();
        let keys: Vec<_> = json.as_object().unwrap().keys().cloned().collect();
        let mut want = ["arch", "cpu", "memory_gb", "os", "os_version", "threads"];
        want.sort_unstable();
        assert_eq!(keys, want);
    }
}
