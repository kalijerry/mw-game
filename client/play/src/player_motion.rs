//! 普通世界与附着空间玩家的运动状态持久化记录（`WorldMeta::records["player.motion"]`）。
//!
//! 只记录恢复所需的项目自有数据与版本号；不写入图形句柄、进程指针或物理库内部状态。
//! 缺失 `player.motion` 的旧存档按 `records["player"]` 位置迁移，速度显式置零并标记未恢复字段。
use glam::{DVec3, Vec3};
use mw_player::cell_at;
use mw_player::{Carried, Look};

/// 元数据记录键。
pub const PLAYER_MOTION_KEY: &str = "player.motion";
/// 当前版本。
pub const PLAYER_MOTION_VERSION: u32 = 1;

/// 玩家运动状态存档记录。
#[derive(Clone, Debug)]
pub struct PlayerMotionSave {
    /// 版本号（写出恒为 [`PLAYER_MOTION_VERSION`]）。
    pub version: u32,
    /// 所属维度稳定标识。
    pub dim: String,
    /// 所在附着空间编号（普通世界为 `None`）。
    pub space: Option<u32>,
    /// 采样游戏时刻（整数毫秒）。
    pub time_ms: u64,
    /// 位置、上一帧位置、速度与朝向（处于空间中时为局部格子坐标）。
    pub carried: Carried,
    /// 是否着地。
    pub on_ground: bool,
    /// 是否蹲伏。
    pub crouching: bool,
    /// 是否匍匐。
    pub prone: bool,
    /// 参考系标识（`"overworld"`、`"ring"` 或 `"vehicle"`）。
    pub frame: String,
    /// 脚下稳定材质标识（如 `"base:ice"`）。
    pub material: Option<String>,
    /// 本次读取是否来自旧 `records["player"]` 迁移。
    #[allow(dead_code)]
    pub migrated_from_legacy: bool,
    /// 旧档迁移时无法恢复、已置缺省值的字段名。
    #[allow(dead_code)]
    pub unrecovered_fields: Vec<String>,
}

impl PlayerMotionSave {
    /// 编码为单行 `key=value` 文本（随 `world.txt` 元数据原子提交）。
    #[must_use]
    pub fn encode(&self) -> String {
        let mut parts = vec![
            format!("v={}", self.version),
            format!("dim={}", self.dim),
            format!("t={}", self.time_ms),
            format!(
                "pos={},{},{}",
                self.carried.pos.x, self.carried.pos.y, self.carried.pos.z
            ),
            format!(
                "prev={},{},{}",
                self.carried.previous.x, self.carried.previous.y, self.carried.previous.z
            ),
            format!(
                "vel={},{},{}",
                self.carried.vel.x, self.carried.vel.y, self.carried.vel.z
            ),
            format!("look={},{}", self.carried.look.yaw, self.carried.look.pitch),
            format!("ground={}", u8::from(self.on_ground)),
            format!("crouch={}", u8::from(self.crouching)),
            format!("prone={}", u8::from(self.prone)),
            format!("frame={}", self.frame),
        ];
        if let Some(space) = self.space {
            parts.push(format!("space={space}"));
        }
        if let Some(mat) = &self.material {
            if !mat.is_empty() {
                parts.push(format!("mat={mat}"));
            }
        }
        parts.join(" ")
    }

    /// 由旧存档只有 `records["player"]` 位置时迁入统一结构（幂等）。
    // 旧档兼容：开档路径已移除，迁移代码暂留。
    #[allow(dead_code)]
    #[must_use]
    pub fn from_legacy_feet(dim: &str, feet: DVec3) -> Self {
        Self {
            version: PLAYER_MOTION_VERSION,
            dim: dim.to_owned(),
            space: None,
            time_ms: 0,
            carried: Carried {
                pos: feet,
                previous: feet,
                vel: Vec3::ZERO,
                look: Look {
                    yaw: 0.0,
                    pitch: 0.0,
                },
            },
            on_ground: false,
            crouching: false,
            prone: false,
            frame: "overworld".to_owned(),
            material: None,
            migrated_from_legacy: true,
            unrecovered_fields: vec!["vel".into(), "look".into(), "contact".into()],
        }
    }
}

impl crate::VoxelGame {
    /// 采集当前玩家运动状态快照供同批次写入 `world.txt`。
    pub(crate) fn capture_player_motion(
        &self,
        active_dim: &mw_worldgen::dimension::DimensionId,
        is_single_dim: bool,
    ) -> PlayerMotionSave {
        use mw_world::BlockRegistry;
        let feet = self.player.body.pos;
        let (space_key, frame_name, mat_under) = if is_single_dim {
            let (sp, frame, mat) = self.dim.spaces.motion_context();
            let mat = if sp.is_some() {
                mat
            } else {
                let under = cell_at(feet - glam::DVec3::Y * 0.05);
                self.block(mw_world::BlockPos::new(under.x, under.y, under.z))
                    .and_then(|id| self.registry.def(id).map(|d| d.name.clone()))
            };
            (sp, frame.to_owned(), mat)
        } else {
            (None, "overworld".to_owned(), None)
        };
        PlayerMotionSave {
            version: PLAYER_MOTION_VERSION,
            dim: active_dim.as_str().to_owned(),
            space: space_key,
            time_ms: self.dim.simulation.now_ms(),
            carried: Carried {
                pos: feet,
                previous: self.player.previous(),
                vel: self.player.body.vel,
                look: self.player.look,
            },
            on_ground: self.player.body.on_ground,
            crouching: self.player.body.crouching,
            prone: self.player.body.prone,
            frame: frame_name,
            material: mat_under,
            migrated_from_legacy: false,
            unrecovered_fields: Vec::new(),
        }
    }
}
