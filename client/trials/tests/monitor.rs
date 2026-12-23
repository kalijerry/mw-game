//! 监控屏场景搭完重开后，两面屏墙都放得出画面，探头有电。

mod served;

use mw_world::spectacle::SpectacleKind;
use served::Served;

#[test]
fn both_screen_walls_show_a_live_camera() {
    let trial = Served::trial("monitor");
    trial.frames(240);
    let monitors: Vec<_> = trial
        .stage(|s| s.spectacles().unwrap())
        .into_iter()
        .filter_map(|s| match s.kind {
            SpectacleKind::Monitor { camera, .. } => Some(((camera.x, camera.z), s.permille > 0)),
            _ => None,
        })
        .collect();
    assert_eq!(monitors.len(), 12);
    assert!(monitors.iter().all(|m| m.1), "{monitors:?}");
    let mut cameras: Vec<_> = monitors.iter().map(|m| m.0).collect();
    cameras.sort_unstable();
    cameras.dedup();
    assert_eq!(cameras, [(0, -6), (8, -7)]);
}
