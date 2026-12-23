//! `--smoke`：不需要显卡的快检。读材质包，开一个临时的本地世界，确认能出网格并且玩家落地。

use crate::headless_host::HeadlessWorld;
use mw_player::FrameInput;
use mw_stream::{LodRing, StreamConfig};
use std::time::Duration;

pub(crate) fn run() -> Result<(), String> {
    let (models, problems) = crate::voxel_pack::models();
    if let Some(p) = problems.first() {
        return Err(mw_ui::i18n::tr_args(
            "desk.main.pack_problem",
            &[("problem", p)],
        ));
    }
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        lod: Vec::<LodRing>::new(),
        ..StreamConfig::default()
    };
    let mut world = HeadlessWorld::create(&models, 2026, cfg)?;
    let mut meshes = 0;
    for _ in 0..3000 {
        meshes += world.frame(&FrameInput::default(), 1. / 60.);
        if meshes > 0 && world.game.player().body.on_ground {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    Err(mw_ui::i18n::tr_args(
        "desk.main.world_timeout",
        &[("meshes", &meshes.to_string())],
    ))
}
