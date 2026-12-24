//! 调试器的服务端操作记录：默认不给房主以外的人；打开共享后，打空的那一下能看到
//! 服务端认定的双方位置和拒绝原因；别人的记录取不到。

use super::{rig::*, struck_state};
use anyhow::Result;
use mw_network::authority::{AuthorityCommand, RefuseRule};
use mw_network::Mode;

#[tokio::test]
async fn a_missed_swing_is_recorded_and_only_its_owner_can_read_it() -> Result<()> {
    let r = rig(Some(struck_state()), true).await?;
    r.join().await?;
    r.tick(5)?;
    let mob = r.mobs().await?[0].id;
    let cmd = AuthorityCommand::Attack {
        actor_id: mob,
        seen: None,
        at_ms: 0,
    };
    let off = r.next();
    assert!(r.client.submit_command(Mode::Tcp, off, &cmd).await.is_err());
    let asked = r.client.fetch_op_records(Mode::Tcp, &[off.0]).await?;
    assert_eq!(asked, None, "没开共享不给");

    r.auth.share_op_records(true);
    let op = r.next();
    assert!(r.client.submit_command(Mode::Tcp, op, &cmd).await.is_err());
    let got = r.client.fetch_op_records(Mode::Tcp, &[off.0, op.0]).await?;
    let got = got.expect("开了共享");
    assert_eq!(got.len(), 1, "关着的时候不记");
    let record = got[0];
    assert_eq!(record.op, op.0);
    assert!(record.received_us <= record.started_us && record.started_us <= record.ended_us);
    let reject = record.reject.expect("超出触达");
    assert_eq!(usize::from(reject.rule), RefuseRule::OutOfReach as usize);
    assert!(reject.actual > reject.limit);
    assert!(record.own.is_some() && record.target.is_some());
    assert_eq!(record.cooldown_left_ms, Some(0));

    let other = r.other().await?;
    let theirs = other.fetch_op_records(Mode::Tcp, &[op.0]).await?;
    assert_eq!(theirs, Some(Vec::new()), "别人的操作号取不到东西");
    Ok(())
}
