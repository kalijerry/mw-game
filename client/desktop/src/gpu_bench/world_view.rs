//! 固定机位可选择与普通游戏相同的视距和镜头，不读写玩家的设置文件。

use mw_stream::{CoverRings, StreamConfig};
use serde_json::{json, Value};

/// 设定视距用的远裁剪面。
pub(super) fn far_plane(radius: i32) -> f32 {
    (radius as f32 * 16. * 1.5).max(220.)
}

pub(super) struct WorldView {
    pub stream: StreamConfig,
    pub fov: f32,
    pub far: f32,
    pub bushy: i32,
    pub cover: CoverRings,
    detail: i32,
}

impl WorldView {
    pub fn new(radius: i32) -> Self {
        let settings = mw_ui::Settings::default();
        let detail = (crate::fast_raster::detail(settings.detail_distance) as i32).min(radius);
        let bushy = settings.bushy_leaves
            && !crate::fast_raster::enabled()
            && std::env::var("MW_LEAVES").as_deref() != Ok("0");
        Self {
            stream: StreamConfig::for_view(radius, detail, crate::fast_raster::enabled()),
            fov: settings.fov,
            far: far_plane(radius),
            bushy: if bushy {
                crate::voxel_app::BUSHY_CHUNKS
            } else {
                0
            },
            cover: crate::voxel_app::cover_from_env(),
            detail,
        }
    }

    pub fn note(&self) -> String {
        let rings: Vec<_> = self
            .stream
            .lod
            .iter()
            .map(|r| format!("从 {} 区块起合并 {} 格", r.from, r.step))
            .collect();
        let lod = if rings.is_empty() {
            "全程细网格".to_owned()
        } else {
            rings.join("，")
        };
        format!(
            "普通世界视距，水平 {}、上下各 {} 区块，{lod}。视野 {}°，基础档远裁剪面 {} 格。",
            self.stream.radius_h, self.stream.radius_v, self.fov, self.far
        )
    }

    pub fn to_json(&self) -> Value {
        let lod: Vec<_> = self
            .stream
            .lod
            .iter()
            .map(|r| json!({"from": r.from, "step": r.step}))
            .collect();
        json!({
            "radius_v": self.stream.radius_v, "detail_distance": self.detail, "lod": lod,
            "fov": self.fov, "basic_far": self.far, "bushy": self.bushy, "cover": self.cover,
        })
    }
}
