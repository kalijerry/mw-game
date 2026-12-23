//! 联机时载具断成两截：断下来的那截上的工厂机器带着里面的东西走，停回地上也不多不少。

use anyhow::{anyhow, Context, Result};
use mw_coord::{coord, Coord};
use mw_factory_host::MachineWindow;
use mw_fleet::{pocket, SpaceKey};
use mw_network::{authority::AuthorityCommand, identity::Identity, Mode};
use mw_session::OpId;
use mw_world::BlockPos;

mod garage;
#[allow(dead_code)]
mod support;
use garage::{blocks_with_machines, held, write_save, Me, CORE, FLOOR};

/// 那一格的机器里有几块铜煤；没有机器时是 `None`。
async fn coal(me: &Me, at: [Coord; 3]) -> Result<Option<u32>> {
    let (_, snap) = me.up.client.fetch_machine(Mode::Tcp, at).await?;
    let Some(bytes) = snap.data else {
        return Ok(None);
    };
    let w = MachineWindow::decode(&bytes).map_err(|e| anyhow!(e))?;
    let held = w.inputs.iter().filter(|(k, _)| k.ends_with("coal"));
    Ok(Some(held.map(|(_, n)| n).sum()))
}

#[tokio::test]
async fn a_machine_goes_with_the_piece_that_breaks_off() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    // 机器一开始就在右后轮的支架上。
    let at = [CORE[0] + coord(2), CORE[1], CORE[2] + coord(1)];
    let crusher = (BlockPos::new(at[0], at[1], at[2]), "base:crusher");
    let spawn = [12, i64::from(FLOOR), 9];
    write_save(&dir, &blocks_with_machines()?, spawn, &[crusher], None)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let mut me = Me::join(&dir, &id, 1).await?;
    me.ticks(2)?;
    me.give("coal", 5).await?;
    me.op += 1;
    let put = AuthorityCommand::Factory {
        pos: at,
        kind: 0,
        item: "coal".into(),
        count: 5,
        expect_rev: 0,
    };
    me.up
        .client
        .submit_command(Mode::Tcp, OpId(me.op), &put)
        .await
        .context("insert")?;
    me.send(0, 0, CORE).await?;
    let car = me.look(None).await?.vehicles[0].clone();
    let core = car.core.context("core")?;
    let beside = |d: [Coord; 3]| [0, 1, 2].map(|i| core[i] + d[i]);
    let pouch = |key, c: [Coord; 3]| {
        let p = pocket(SpaceKey(key), BlockPos::new(c[0], c[1], c[2]));
        [p.x, p.y, p.z]
    };
    me.drive(&car, 0.0, 2).await?;
    let on_arm = pouch(car.key, beside([2, 0, 1]));
    me.drive(&car, 0.0, 10).await?;
    assert_eq!(coal(&me, on_arm).await?, Some(5));

    // 挖断支架：断下来的那截带着机器和里面的煤。
    me.edit(car.key, beside([1, -1, 1]), 0, None)
        .await
        .context("cut")?;
    me.drive(&car, 0.0, 10).await?;
    let frame = me.look(None).await?;
    assert_eq!(frame.vehicles.len(), 2);
    let piece = frame.vehicles.iter().find(|v| v.key != car.key);
    let piece = piece.context("piece")?;
    let there = pouch(piece.key, beside([2, 0, 1]));
    assert_eq!(coal(&me, there).await?, Some(5));
    assert!(coal(&me, on_arm).await.map_or(true, |n| n.is_none()));

    // 残骸停稳以后放回地上，机器还是那台。
    me.drive(&car, 0.0, 280).await?;
    let frame = me.look(None).await?;
    assert_eq!(frame.vehicles.len(), 1, "残骸还没放回地上");
    let guess = piece
        .pose
        .point_out(beside([2, 0, 1]).map(|v| v as f64 + 0.5));
    let guess = guess.map(|v| v.floor() as Coord);
    let mut found = None;
    for n in 0..7 * 7 * 5 {
        let spot = [
            guess[0] + coord(n % 7 - 3),
            guess[1] + coord(n / 49 - 2),
            guess[2] + coord(n / 7 % 7 - 3),
        ];
        found = found.or(coal(&me, spot).await?);
    }
    assert_eq!(found, Some(5));
    assert_eq!(held(&me, "coal").await?, 0);
    me.up.handle.abort();
    Ok(())
}
