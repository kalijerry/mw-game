//! 铁甲蒸汽海战可选玩法包的接线模块。
//!
//! 本模块只持有跨重启的开局箱标记与沉舰/打捞统计，以及海战包特有的物资、打捞清单与配方门槛数据。
//! 物理浮力、装甲变形、炮弹弹道与敌舰 AI 仍在既有底座与权威服务中按统一规则运行。
#![warn(missing_docs)]
#![deny(missing_docs)]
#![forbid(unsafe_code)]

pub mod data;

use mw_runtime::{
    BuildError, Builder, Context, Module, PackDep, PackManifest, SemVer, System, Wake,
};

/// 海战玩法包系统与存档域标识。
pub const NAVAL_ID: &str = "base:naval";

/// 存档二进制布局版本号。
const SAVE_VERSION: u32 = 1;
/// 存档固定字节数：1 字节开局标记 + 3 个档位沉舰计数 + 1 个已打捞残骸总数。
const SAVE_BYTES: usize = 1 + 4 * 4;

/// 海战玩法包静态清单；依赖 `blocks` 以确保载具与舰炮方块已登记。
pub const MANIFEST: PackManifest = PackManifest {
    id: "naval",
    version: SemVer::new(0, 2, 0),
    engine_min: SemVer::new(0, 2, 0),
    deps: &[PackDep {
        id: "blocks",
        min_version: SemVer::new(0, 2, 0),
    }],
    conflicts: &[],
    namespaces: &["naval"],
    domains: &[NAVAL_ID],
};

/// 挂载到权威主维度的海战玩法包模块。
pub struct NavalModule;

impl Module for NavalModule {
    fn id(&self) -> &'static str {
        NAVAL_ID
    }

    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(NavalSystem::default())
    }
}

/// 海战玩法包只读快照。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NavalSnapshot {
    /// 出生点旁的船厂开局补给箱是否已放置。
    pub starter_placed: bool,
    /// 各档位（0..=2）已释放打捞物料的敌舰数量。
    pub sunk_by_tier: [u32; 3],
    /// 已释放打捞物料的残骸总数。
    pub salvaged_wrecks: u32,
}

#[derive(Default)]
struct NavalSystem {
    state: NavalSnapshot,
}

impl NavalSystem {
    fn apply(&mut self, line: &str) -> Result<(), String> {
        if line == "starter_done" {
            self.state.starter_placed = true;
            return Ok(());
        }
        if let Some(raw_tier) = line.strip_prefix("wreck ") {
            let tier: usize = raw_tier
                .trim()
                .parse()
                .map_err(|_| format!("invalid wreck tier: {raw_tier}"))?;
            let slot = tier.min(self.state.sunk_by_tier.len() - 1);
            self.state.sunk_by_tier[slot] = self.state.sunk_by_tier[slot].saturating_add(1);
            self.state.salvaged_wrecks = self.state.salvaged_wrecks.saturating_add(1);
            return Ok(());
        }
        Err(format!("unknown naval command: {line}"))
    }
}

impl System for NavalSystem {
    type Snapshot = NavalSnapshot;

    fn name(&self) -> &'static str {
        NAVAL_ID
    }

    fn version(&self) -> u32 {
        SAVE_VERSION
    }

    fn first_wake(&self) -> Wake {
        Wake::Idle
    }

    fn tick(&mut self, _ctx: &mut Context<'_>) -> Wake {
        Wake::Idle
    }

    fn command_as(&mut self, _player: u64, _now: u64, payload: &[u8]) -> Result<Vec<u8>, String> {
        let line = std::str::from_utf8(payload).map_err(|_| "naval command must be utf-8")?;
        self.apply(line.trim())?;
        Ok(Vec::new())
    }

    fn snapshot(&self) -> NavalSnapshot {
        self.state
    }

    fn save(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(SAVE_BYTES);
        out.push(u8::from(self.state.starter_placed));
        for count in self.state.sunk_by_tier {
            out.extend_from_slice(&count.to_le_bytes());
        }
        out.extend_from_slice(&self.state.salvaged_wrecks.to_le_bytes());
        out
    }

    fn restore(&self, version: u32, bytes: &[u8]) -> Result<Self, String> {
        if version != SAVE_VERSION {
            return Err(format!("naval save version mismatch: {version}"));
        }
        if bytes.len() != SAVE_BYTES {
            return Err(format!("invalid naval save length: {}", bytes.len()));
        }
        let starter_placed = match bytes[0] {
            0 => false,
            1 => true,
            other => return Err(format!("invalid naval starter flag: {other}")),
        };
        let read_u32 = |off: usize| -> u32 {
            u32::from_le_bytes([bytes[off], bytes[off + 1], bytes[off + 2], bytes[off + 3]])
        };
        Ok(Self {
            state: NavalSnapshot {
                starter_placed,
                sunk_by_tier: [read_u32(1), read_u32(5), read_u32(9)],
                salvaged_wrecks: read_u32(13),
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_and_save_restore_round_trip() {
        let mut sys = NavalSystem::default();
        assert!(!sys.snapshot().starter_placed);
        sys.command_as(0, 0, b"starter_done").unwrap();
        sys.command_as(0, 0, b"wreck 0").unwrap();
        sys.command_as(0, 0, b"wreck 1").unwrap();
        sys.command_as(0, 0, b"wreck 9").unwrap();
        let snap = sys.snapshot();
        assert!(snap.starter_placed);
        assert_eq!(snap.sunk_by_tier, [1, 1, 1]);
        assert_eq!(snap.salvaged_wrecks, 3);

        let bytes = sys.save();
        assert_eq!(bytes.len(), SAVE_BYTES);
        let restored = sys.restore(SAVE_VERSION, &bytes).unwrap();
        assert_eq!(restored.snapshot(), snap);
        assert!(sys.restore(SAVE_VERSION + 1, &bytes).is_err());
        assert!(sys.restore(SAVE_VERSION, &bytes[..4]).is_err());
        assert!(sys.command_as(0, 0, b"unknown").is_err());
        assert!(sys.command_as(0, 0, b"wreck bad").is_err());
    }

    #[test]
    fn manifest_and_salvage_tiers_are_valid() {
        assert_eq!(MANIFEST.id, "naval");
        assert_eq!(MANIFEST.domains, &[NAVAL_ID]);
        assert_eq!(MANIFEST.deps[0].id, "blocks");
        assert_eq!(data::STARTER_SUPPLIES.len(), 12);
        assert_eq!(data::salvage_cargo(0).len(), 5);
        assert_eq!(data::salvage_cargo(1).len(), 5);
        assert_eq!(data::salvage_cargo(2).len(), 5);
        assert_eq!(data::salvage_cargo(99), data::salvage_cargo(2));
        assert!(data::NAVAL_ITEMS_JSON.contains("salvage_steel"));
        assert!(data::NAVAL_RECIPE_GATES_JSON.contains("gun_ring_heavy"));
    }
}
