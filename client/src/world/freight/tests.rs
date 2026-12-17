use super::*;
use crate::world::Motion;
use serde_json::json;

fn aim(w: &mut World, target: Vec3) {
    let dir = (target - w.eye).normalize();
    w.yaw = dir.x.atan2(-dir.z);
    w.pitch = dir.y.asin();
}

fn check(w: &World, expected: [u32; 6]) {
    let view = &w.view()["freight"];
    let counts = ["source", "transit", "sink", "ground", "loose", "packed"]
        .map(|key| view[key].as_u64().unwrap() as u32);
    assert_eq!(counts, expected);
    assert_eq!(counts.iter().sum::<u32>(), 256);
    let restored = World::restore(&w.save()).unwrap();
    assert_eq!(restored.view(), w.view());
    assert_eq!(restored.save(), w.save());
}

#[test]
fn recover_a_loose_drop_then_deliver_without_a_global_order() {
    let mut w = World::transport();
    assert!(w.command("order", 100).is_err());
    assert!(w.view().get("orders").is_none());
    assert_eq!(w.target(), Some([0; 3]));
    check(&w, [236, 20, 0, 0, 0, 0]);
    w.use_pipe(true, PipeKind::Open, false).unwrap();
    assert_eq!(w.view()["freight"]["rate"], 0);
    assert!(w.undo().is_err());
    check(&w, [236, 16, 0, 4, 0, 0]);
    w = World::restore(&w.save()).unwrap();
    w.advance(50_000);
    check(&w, [236, 16, 0, 4, 0, 0]);
    w.eye = Vec3::new(0.5, 1.72, 2.);
    for _ in 0..10 {
        w.step(Motion::default(), 1. / 120.);
    }
    check(&w, [236, 16, 0, 0, 4, 0]);
    aim(&mut w, Vec3::new(0.5, 0., 0.5));
    w.use_pipe(false, PipeKind::Sealed, false).unwrap();
    assert_eq!(w.view()["freight"]["target_rate"], 8);
    assert_eq!(w.view()["freight"]["rate"], 4);
    w.advance(750);
    check(&w, [232, 16, 4, 0, 4, 0]);
    w.eye = Vec3::new(-2.5, 1.72, 3.);
    aim(&mut w, Vec3::new(-2.5, 0.5, 0.5));
    assert_eq!(w.target(), Some(SOURCE));
    w.use_pipe(false, PipeKind::Open, false).unwrap();
    check(&w, [236, 16, 4, 0, 0, 0]);
    w.advance(100_000);
    check(&w, [172, 20, 64, 0, 0, 0]);
    w.eye = Vec3::new(3.5, 1.72, 3.);
    aim(&mut w, Vec3::new(3.5, 0.5, 0.5));
    assert_eq!(w.target(), Some(SINK));
    w.use_pipe(false, PipeKind::Open, false).unwrap();
    check(&w, [168, 20, 4, 0, 64, 0]);
}

#[test]
fn sealed_contents_survive_real_player_use_and_reloading() {
    let mut w = World::transport();
    w.use_pipe(true, PipeKind::Open, false).unwrap();
    w.eye = Vec3::new(0.5, 1.72, 2.);
    aim(&mut w, Vec3::new(0.5, 0., 0.5));
    assert!(w.use_pipe(false, PipeKind::Open, false).is_err());
    w.pickup_nearby();
    w.use_pipe(false, PipeKind::Sealed, false).unwrap();
    w.advance(1_000);
    assert_eq!(w.view()["freight"]["target_cargo"], 4);
    w.use_pipe(true, PipeKind::Open, false).unwrap();
    check(&w, [232, 12, 4, 4, 4, 0]);
    let mut loaded = World::restore(&w.save()).unwrap();
    loaded.pickup_nearby();
    check(&loaded, [232, 12, 4, 0, 4, 4]);
    let mut again = World::restore(&loaded.save()).unwrap();
    again.use_pipe(false, PipeKind::Sealed, false).unwrap();
    check(&again, [232, 16, 4, 0, 4, 0]);
    let (_, kind, count, elapsed) = again
        .freight()
        .unwrap()
        .pipes()
        .find(|p| p.0 == [0; 3])
        .unwrap();
    assert_eq!((kind, count, elapsed), (PipeKind::Sealed, 4, 250));
}

#[test]
fn reject_invalid_pipe_layout_and_unsettled_world() {
    let mut w = World::transport();
    let save: Value = serde_json::from_str(&w.save()).unwrap();
    let ledger: Value = serde_json::from_str(save["transport"].as_str().unwrap()).unwrap();
    for cell in [[0, -1, 0], [0, 11, 0], SOURCE, SINK, [i32::MAX, 0, 0]] {
        for state in ["installed", "ground"] {
            let mut bad = ledger.clone();
            bad["parts"][2]["location"] = json!({state:cell});
            let mut doc = save.clone();
            doc["transport"] = json!(bad.to_string());
            assert!(World::restore(&doc.to_string()).is_err());
        }
    }
    let mut stale = save.clone();
    let mut data = ledger;
    data["parts"][4]["elapsed_ms"] = json!(1000);
    stale["transport"] = json!(data.to_string());
    assert!(World::restore(&stale.to_string()).is_err());
    for (key, value) in [
        ("freight_version", json!(2)),
        ("eye", json!([0.4, 0.6, 0.5])),
    ] {
        let mut bad = save.clone();
        bad[key] = value;
        assert!(World::restore(&bad.to_string()).is_err());
    }
    w.eye = Vec3::new(-2.5, 1.72, 3.);
    aim(&mut w, Vec3::new(-2.5, 0.5, 0.5));
    assert_eq!(w.target(), Some(SOURCE));
    let before = w.save();
    assert!(w.use_pipe(true, PipeKind::Open, false).is_err());
    assert_eq!(w.save(), before);
}
