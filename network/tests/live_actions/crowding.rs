//! 不能把实心方块放进别人身体里：按名字放置与手持右键两条入口都要拒，不扣料。

use crate::rig::{give, rig};
use anyhow::Result;
use mw_network::{
    authority::{AuthorityCommand, CommandOutcome, PlayerMove, PlayerPose, RefuseRule},
    Mode,
};
use mw_session::OpId;
use mw_world::BlockId;

#[tokio::test]
async fn a_solid_block_never_goes_into_another_player() -> Result<()> {
    let r = rig().await?;
    // B 入场站在出生点 (0,1,0) 上，身体占脚下那格和头那格。
    let (_, here) =
        r.b.update_presence(Mode::Tcp, PlayerMove::default())
            .await?;
    assert_eq!(here.pose.feet, [0.5, 1.0, 0.5]);
    give(&r.a, 1, "sand", 2).await?;
    let by_name = AuthorityCommand::PlaceBlock {
        pos: [0, 1, 0],
        block: "base:sand".into(),
    };
    // 点 (0,0,0) 的顶面，落点同样是 B 的脚下那格。
    let by_hand = AuthorityCommand::Use {
        pos: [0, 0, 0],
        face: 2,
        hand: 0,
        look: mw_network::authority::LOOK_NONE,
        expect_chunk_rev: 0,
    };
    for (op, cmd) in [(2, &by_name), (3, &by_hand)] {
        assert!(r.a.submit_command(Mode::Tcp, OpId(op), cmd).await.is_err());
        let got = r.a.query_command(Mode::Tcp, OpId(op), cmd).await?;
        assert!(
            matches!(got, CommandOutcome::NotExecuted(w) if w.rule == RefuseRule::TargetOccupied),
            "{got:?}"
        );
    }
    assert_eq!(r.block((0, 1, 0)).await?, BlockId(0));
    assert_eq!(r.count(7, "base:sand")?, 2, "被拒不扣料");

    // B 走开一格后照常能放。
    let step = PlayerMove {
        lease: here.lease,
        sequence: 1,
        pose: Some(PlayerPose {
            feet: [0.5, 1.0, 1.4],
            ..here.pose
        }),
    };
    r.b.update_presence(Mode::Tcp, step).await?;
    r.a.submit_command(Mode::Tcp, OpId(4), &by_name).await?;
    assert_ne!(r.block((0, 1, 0)).await?, BlockId(0));
    assert_eq!(r.count(7, "base:sand")?, 1);
    Ok(())
}
