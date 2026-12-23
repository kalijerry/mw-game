use super::*;
use mw_coord::coord3;

#[test]
fn large_world_coords_roundtrip_in_egocentric_state() {
    let far: Coord = 50_000_000_000;
    let state = EgocentricState {
        sim_tick: 120,
        position: [far as f64 + 0.5, 64.0, -0.5],
        block_pos: [far, 64, -1],
        yaw_deg: 90.0,
        pitch_deg: -15.0,
        grounded: true,
        in_fluid: false,
        crouching: false,
        health: Some(20.0),
        max_health: Some(20.0),
        hunger: Some(18.0),
        crosshair: Some(CrosshairTarget {
            block_pos: [far + 2, 64, -1],
            face: [-1, 0, 0],
            distance: 2.0,
            block_id: Some("base:stone".to_string()),
            entity_id: None,
            in_reach: true,
        }),
        active_screen: None,
        hotbar_slot: 0,
        held_item: None,
        pointer_locked: true,
    };
    let raw = serde_json::to_string(&state).unwrap();
    let decoded: EgocentricState = serde_json::from_str(&raw).unwrap();
    assert_eq!(decoded, state);
    assert_eq!(decoded.block_pos[0], far);
    assert_eq!(coord3([0, 64, 0])[1], 64);
}

#[test]
fn audio_cue_flags_roundtrip() {
    let cue = AudioCue {
        seq: 7,
        sim_tick: 42,
        cue_id: "sfx.step".to_string(),
        channel: AudioChannel::Sfx,
        azimuth_deg: -45.0,
        distance_band: AudioDistanceBand::Near,
        gain: 0.65,
        muted: false,
        occluded: true,
        dropped: false,
    };
    let raw = serde_json::to_string(&cue).unwrap();
    let decoded: AudioCue = serde_json::from_str(&raw).unwrap();
    assert_eq!(decoded, cue);
}
