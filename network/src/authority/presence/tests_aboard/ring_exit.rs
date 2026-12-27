//! 离环的错误弦被墙挡住时，创造玩家只可在服务端的位置离环，不能借校正穿墙。
use super::{far, rig, PlayerPose, Result, ME, TICKET};
use crate::authority::presence::{aboard, motion};

#[test]
fn ring_phase_correction_only_releases_at_the_authoritative_eye() -> Result<()> {
    let walls: Vec<_> = (0..=5).flat_map(|z| [[-1, 2, z], [1, 2, z]]).collect();
    let mut r = rig(&walls, &[])?;
    assert!(r.ride([0.0; 3])?);
    let p = &r.st.presence.0[&ME];
    let at = r.st.world.now_ms();
    let leave = |ahead: u64| {
        let mut local = r.start.map(f64::from);
        let height = motion::eye_height(&p.pose);
        local[1] += height;
        let deck = r.st.decks.at(r.space, at + ahead).unwrap();
        let [x, y, z] = deck.placed.point_out(local);
        PlayerPose {
            feet: [x, y - height, z],
            ..Default::default()
        }
    };
    let judge = |proposal, creative| {
        r.st.judge(ME, &TICKET, (p, p.mode), proposal, (at, creative), None)
    };
    let proposed = leave(450);
    let from = (&p.pose, &p.budget, p.rel_vel, p.mode, p.last_time_ms);
    assert!(aboard::step(&r.st, &TICKET, from, proposed, (at, true), None).is_none());
    let actual = judge(proposed, true).expect("创造玩家可在墙前离环").pose;
    assert!(actual.aboard.is_none());
    assert!(far(actual.feet, leave(0).feet) < 1e-6);
    assert!(far(actual.feet, proposed.feet) > 1.0);
    assert!(judge(proposed, false).is_err(), "生存玩家仍被墙挡住");
    assert!(judge(leave(900), true).is_err(), "不能借任意环角要求校正");
    let mut off_plane = proposed;
    off_plane.feet[2] += 5.;
    assert!(judge(off_plane, true).is_err(), "偏离环面不能校正");
    Ok(())
}
