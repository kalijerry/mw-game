//! 饿着肚子只是跑不快：上船、乘船乘车和骑坐骑照旧，下来以后仍跑不快。
use super::tests_path::{rig, Rig, ME};
use anyhow::Result;
use mw_transport::{MOUNT_KIND, MOUNT_SEAT_UP};

const SEAT: f64 = 1. + MOUNT_SEAT_UP as f64;

/// 从 `from` 起朝东走 `n` 步，每步 20 毫秒走 `each` 格，返回停在哪和被拉回几次。
fn go(r: &mut Rig, [x, y]: [f64; 2], each: f64, n: u8) -> (f64, u32) {
    let way: Vec<_> = (1..=n).map(|i| [x + f64::from(i) * each, y, 1.5]).collect();
    r.wait(u64::from(n) * 20);
    let steps = r.steps(&way);
    let seen = r.send(steps, false);
    (seen.pose.feet[0], seen.turn)
}

#[test]
fn a_hungry_player_still_boards_and_rides() -> Result<()> {
    let mut r = rig(&[])?;
    let hungry = mw_mod_diet::PlayerDiet::from_text("standard 6").expect("饱食");
    r.st.life.diets.state.insert(ME.0, hungry);
    assert!(r.st.life.diets.sprint_blocked(ME.0));
    let mount =
        r.st.wildlife
            .spawn_vehicle(MOUNT_KIND, [4_500, 1_000, 1_500], 0);
    let mount = mount.expect("生成坐骑");

    // 坐骑在三格外，右键以后一步坐到鞍上。
    r.st.wildlife.set_rider(ME.0, Some(mount));
    assert_eq!(go(&mut r, [1.5, SEAT], 3., 1), (4.5, 0));
    // 照坐骑的全速，每秒七格半。
    let (x, turn) = go(&mut r, [4.5, SEAT], 0.15, 60);
    assert!((x - 13.5).abs() < 0.01 && turn == 0, "{x} {turn}");
    let at = r.st.wildlife.vehicle(mount).map(|(_, p)| p.pos_mm[0]);
    assert_eq!(at, Some(13_500));

    // 下来以后还是跑不快。
    r.st.wildlife.set_rider(ME.0, None);
    r.st.presence.0.get_mut(&ME).unwrap().pose.feet = [1.5, 1., 1.5];
    let (_, turn) = go(&mut r, [1.5, 1.], 0.15, 60);
    assert_eq!(turn, 1);
    Ok(())
}
