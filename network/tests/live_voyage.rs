//! 联机远行：舱不全时不动，搭好后右键起航扣燃料、到远外域，右键返航信标回本土。

use anyhow::Result;
use mw_coord::Coord;
use mw_network::Mode;
use mw_session::OpId;
use mw_voyage::capsule::{Ship, CONSOLE_DEEP, CONSOLE_NEAR, CONSOLE_REEF};

#[allow(dead_code)]
mod voyage_support;
use voyage_support::*;

#[tokio::test]
async fn a_capsule_launches_on_the_server_and_the_beacon_brings_the_player_back() -> Result<()> {
    let Rig { c, home: _home, .. } = rig(false).await?;
    let start = join(&c).await?;
    assert!(!right_click(&c, 3, AT).await, "没带燃料不起航");
    c.submit_server_command(Mode::Tcp, OpId(1), "/give coke 100")
        .await?;

    assert!(!right_click(&c, 2, BARE).await, "光有控制台不起航");
    assert_eq!(count(&c, "coke").await?, 100);
    assert!(right_click(&c, 5, AT).await, "搭好就起航");

    let away = join(&c).await?;
    assert_eq!(count(&c, "coke").await?, 20, "往返 160 份，焦炭每个 2 份");
    // 信标立在落点右边两格，高度随地形。
    let beacon_y = away[1].floor() as Coord;
    let mut back = false;
    for (op, dy) in (10..).zip([0, -1, 1, -2, 2, -3, 3]) {
        if right_click(&c, op, [2, beacon_y + dy, 0]).await {
            back = true;
            break;
        }
    }
    assert!(back, "右键信标返航，落点 {away:?}");
    let home_again = join(&c).await?;
    assert_eq!(home_again, start);

    // 再走一趟：手里剩 20 个，补 60 个，落回信标旁，再扣一趟往返。
    c.submit_server_command(Mode::Tcp, OpId(30), "/give coke 60")
        .await?;
    assert!(right_click(&c, 31, AT).await, "第二次起航");
    let again = join(&c).await?;
    assert_eq!(count(&c, "coke").await?, 0, "第二次又付了一趟往返");
    assert!(
        (again[0] - 2.5).abs() <= 2.0 && (again[2] - 0.5).abs() <= 2.0,
        "落回信标旁：{again:?}"
    );
    Ok(())
}

/// 一级舱去近外域、三级舱去深外域、浮礁舱去浮礁带，扣各自航段的燃料，都能返航。
#[tokio::test]
async fn the_other_capsules_fly_there_and_back() -> Result<()> {
    for ship in [
        Ship::of_console(CONSOLE_NEAR).unwrap(),
        Ship::of_console(CONSOLE_DEEP).unwrap(),
        Ship::of_console(CONSOLE_REEF).unwrap(),
    ] {
        let home = tempfile::tempdir()?;
        make_save_with(&home.path().join("save"), ship.console, false)?;
        let Rig { c, home: _home, .. } = serve(home).await?;
        let start = join(&c).await?;
        c.submit_server_command(Mode::Tcp, OpId(1), "/give coke 128")
            .await?;
        assert!(right_click(&c, 2, AT).await, "{} 起航", ship.region);
        let away = join(&c).await?;
        let left = 128 - ship.fuel().div_ceil(2) as u32;
        assert_eq!(count(&c, "coke").await?, left, "{}", ship.region);
        let beacon_y = away[1].floor() as Coord;
        // 信标在落点右边两格：浮礁带的落点不在出生那一列。
        let (x, z) = (away[0].floor() as Coord + 2, away[2].floor() as Coord);
        let mut back = false;
        for (op, dy) in (10..).zip([0, -1, 1, -2, 2, -3, 3]) {
            if right_click(&c, op, [x, beacon_y + dy, z]).await {
                back = true;
                break;
            }
        }
        assert!(back, "{} 返航，落点 {away:?}", ship.region);
        assert_eq!(join(&c).await?, start);
    }
    Ok(())
}

/// 外域里右键前哨控制台，服务端认得它。
#[tokio::test]
async fn the_outpost_console_answers_on_the_server() -> Result<()> {
    let home = tempfile::tempdir()?;
    make_outpost_save(&home.path().join("save"))?;
    let Rig { c, home: _home, .. } = serve(home).await?;
    join(&c).await?;
    c.submit_server_command(Mode::Tcp, OpId(1), "/give coke 128")
        .await?;
    assert!(right_click(&c, 2, AT).await, "起航");
    join(&c).await?;
    assert!(right_click(&c, 3, OUTPOST).await, "控制台有回应");
    Ok(())
}
