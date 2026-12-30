//! 联机时载具带着整机、储罐出门：停回地上内容和设置都在；车上挖掉整机不留占位；只有记不住的设备出发时点名。

use anyhow::{anyhow, ensure, Context, Result};
use mw_coord::{coord, Coord};
use mw_factory_host::{MachineWindow, TankWindow};
use mw_mod_factory::{recipe_item, Kind};
use mw_mod_logistics::site::Tanks;
use mw_network::{authority::AuthorityCommand, identity::Identity, Mode};
use mw_save::{ChunkStore, DirStore};
use mw_session::OpId;
use mw_world::{BlockDef, BlockPos, BlockRegistry, Chunk, World, AIR};

mod garage;
#[allow(dead_code)]
mod support;
use garage::{blocks_with_machines, car, held, loose, write_save, Me, CORE, FLOOR};
use support::death::crash;

/// 占好几格的整机：四格宽、三格高、两格深。
const BIG: &str = "base:crusher_t4";
/// 相对核心。
const HOME: [i32; 3] = [0, 1, -2];
const BACK: [i32; 3] = [0, 1, -1];
const COAL: u32 = 40;

fn at(d: [i32; 3]) -> BlockPos {
    let [x, y, z] = [0, 1, 2].map(|i| CORE[i] + coord(d[i]));
    BlockPos::new(x, y, z)
}

fn spawn() -> [i64; 3] {
    [12, i64::from(FLOOR), 9]
}

async fn factory(me: &mut Me, pos: [Coord; 3], kind: Kind, item: &str, count: u32) -> Result<()> {
    me.op += 1;
    let cmd = AuthorityCommand::Factory {
        pos,
        kind: kind.code(),
        item: item.into(),
        count,
        expect_rev: 0,
    };
    let c = &me.up.client;
    let sent = c.submit_command(Mode::Tcp, OpId(me.op), &cmd).await;
    sent.with_context(|| format!("{pos:?} {:?} {item}", kind.code()))?;
    Ok(())
}

async fn window(me: &Me, pos: [Coord; 3]) -> Result<Option<MachineWindow>> {
    let (_, snap) = me.up.client.fetch_machine(Mode::Tcp, pos).await?;
    Ok(snap.data.and_then(|b| MachineWindow::decode(&b).ok()))
}

/// 停车时对齐到格子，在估计位置周围 27 格里找第一个答得上来的。
fn around(guess: [f64; 3]) -> impl Iterator<Item = [Coord; 3]> {
    let guess = guess.map(|v| v.floor() as Coord);
    (0..27).map(move |n| {
        let d = [n % 3 - 1, n / 9 - 1, n / 3 % 3 - 1];
        [0, 1, 2].map(|i| guess[i] + coord(d[i]))
    })
}

async fn coal_on_ground(me: &mut Me) -> Result<u32> {
    let drops = loose(me, &blocks_with_machines()?).await?;
    let coal = drops.iter().filter(|d| d.item.ends_with("coal"));
    Ok(coal.map(|d| d.count).sum())
}

#[tokio::test]
async fn a_big_machine_parks_with_everything_it_held() -> Result<()> {
    for mode in ["creative", "survival"] {
        let home = tempfile::tempdir()?;
        let dir = home.path().join("save");
        let extra = [(at(HOME), BIG)];
        write_save(&dir, &blocks_with_machines()?, spawn(), &extra, None)?;
        let id = Identity::load_or_create(&home.path().join("id"))?;
        let mut me = Me::join(&dir, &id, 1).await?;
        me.ticks(2)?;
        me.give("coal", COAL).await?;
        // 从后排的占位格放料：出生点看不到前排主格。
        let front = [at(BACK).x, at(BACK).y, at(BACK).z];
        factory(&mut me, front, Kind::Insert, "coal", COAL).await?;
        let first = window(&me, front).await?.context("机器")?;
        let recipe = first.recipes.first().context("没有配方")?.id;
        factory(&mut me, front, Kind::Choose, &recipe_item(Some(recipe)), 1).await?;
        me.op += 1;
        let line = format!("/gamemode {mode}");
        let c = &me.up.client;
        c.submit_server_command(Mode::Tcp, OpId(me.op), &line)
            .await
            .context("gamemode")?;
        let before = window(&me, front).await?.context("机器")?;
        assert_eq!(before.choice, Some(recipe));

        me.send(0, 0, CORE).await.context("launch")?;
        me.ticks(60)?;
        assert_eq!(held(&me, "coal").await?, 0, "东西在车上替他收着");
        assert_eq!(coal_on_ground(&mut me).await?, 0);
        // 存两次：停放着的内容每次都要写进去。
        for _ in 0..2 {
            me.up.auth.save_at_boundary(&dir)?;
        }
        crash(me.up).await;
        let mut me = Me::join(&dir, &id, 1000).await?;
        me.ticks(5)?;
        assert_eq!(held(&me, "coal").await?, 0);
        assert_eq!(coal_on_ground(&mut me).await?, 0);
        let view = me.look(None).await?.vehicles[0].clone();
        let core = view.core.context("core")?;
        let aboard = [0, 1, 2].map(|i| (core[i] + coord(HOME[i])) as f64 + 0.5);
        let guess = view.pose.point_out(aboard);
        me.send(3, view.key, [0; 3]).await?;
        me.ticks(5)?;
        assert_eq!(held(&me, "coal").await?, 0, "还在机器里，不用重新装");
        assert_eq!(coal_on_ground(&mut me).await?, 0);
        let mut after = None;
        for spot in around(guess) {
            after = after.or(window(&me, spot).await?);
        }
        let after = after.context("停车后找不到机器")?;
        assert_eq!(
            (after.inputs, after.choice),
            (before.inputs, before.choice),
            "{mode}"
        );
        me.up.handle.abort();
    }
    Ok(())
}

#[tokio::test]
async fn a_big_machine_dug_aboard_leaves_nothing_behind() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let extra = [(at(HOME), BIG)];
    write_save(&dir, &blocks_with_machines()?, spawn(), &extra, None)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let mut me = Me::join(&dir, &id, 1).await?;
    me.ticks(2)?;
    me.give("coal", COAL).await?;
    // 从后排的占位格放料：出生点看不到前排主格。
    let front = [at(BACK).x, at(BACK).y, at(BACK).z];
    factory(&mut me, front, Kind::Insert, "coal", COAL).await?;
    me.send(0, 0, CORE).await?;
    let view = me.look(None).await?.vehicles[0].clone();
    let cells = |f: &mw_network::authority::VehicleFrame| {
        f.vehicles[0]
            .blocks
            .as_ref()
            .map(|b| b.blocks().cells.len())
    };
    let whole = view.blocks.as_ref().map(|b| b.blocks().cells.len());
    assert!(whole > Some(car().len()), "整机跟着上了车：{whole:?}");
    me.drive(&view, 0.0, 30).await?;
    let core = view.core.context("core")?;
    let back = [0, 1, 2].map(|i| core[i] + coord(BACK[i]));
    me.edit(view.key, back, 0, None).await.context("edit")?;
    me.ticks(5)?;
    assert_eq!(
        cells(&me.look(None).await?),
        Some(car().len()),
        "占位格也没了"
    );
    let all = held(&me, "coal").await? + coal_on_ground(&mut me).await?;
    assert_eq!(all, COAL);
    me.up.handle.abort();
    Ok(())
}

#[tokio::test]
async fn fluid_in_a_tank_lasts_through_a_ride_and_a_save() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let blocks = blocks_with_machines()?;
    let spot = [0, 1, -2];
    write_save(&dir, &blocks, spawn(), &[(at(spot), "base:tank")], None)?;
    {
        let mut world = World::new();
        let mut tanks = Tanks::new(&blocks);
        let pos = at(spot);
        world.insert_chunk(pos.chunk(), Chunk::filled(AIR));
        world.set_block(pos, blocks.lookup("base:tank").context("tank")?);
        let tank = tanks.tank_at(&world, pos).context("tank")?;
        let filled = tank.write().unwrap().fill(1, 9_000);
        ensure!(filled == Ok(9_000), "装不下");
        let mut store = DirStore::open(&dir, &blocks)?;
        store.begin_batch();
        let failed = tanks.save_state(&mut store);
        ensure!(failed.is_empty(), "{failed:?}");
        store.flush()?;
    }
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let mut me = Me::join(&dir, &id, 1).await?;
    me.ticks(2)?;
    me.send(0, 0, CORE).await?;
    let view = me.look(None).await?.vehicles[0].clone();
    me.drive(&view, 0.0, 30).await?;
    me.up.auth.save_at_boundary(&dir)?;
    crash(me.up).await;
    let mut me = Me::join(&dir, &id, 1000).await?;
    me.ticks(2)?;
    let view = me.look(None).await?.vehicles[0].clone();
    let core = view.core.context("core")?;
    let aboard = [0, 1, 2].map(|i| (core[i] + coord(spot[i])) as f64 + 0.5);
    let guess = view.pose.point_out(aboard);
    me.send(3, view.key, [0; 3]).await?;
    me.ticks(5)?;
    let mut amount = None;
    for near in around(guess) {
        let (_, snap) = me.up.client.fetch_machine(Mode::Tcp, near).await?;
        if let Some(bytes) = snap.data {
            let win = TankWindow::decode(&bytes).map_err(|e| anyhow!(e))?;
            amount = Some(win.cells[usize::from(win.at)].amount);
            break;
        }
    }
    assert_eq!(amount, Some(9_000));
    me.up.handle.abort();
    Ok(())
}

#[tokio::test]
async fn only_devices_that_forget_are_named_when_setting_off() -> Result<()> {
    for (name, forgets) in [
        ("base:tank", false),
        ("base:door_steel", false),
        ("base:smelter_controller_t1", true),
        ("base:pipe_filter", false),
    ] {
        let home = tempfile::tempdir()?;
        let dir = home.path().join("save");
        let mut blocks = blocks_with_machines()?;
        if blocks.lookup(name).is_none() {
            blocks
                .register(BlockDef::solid(name, 1))
                .map_err(|e| anyhow!(e))?;
        }
        write_save(&dir, &blocks, spawn(), &[(at([1, 0, 0]), name)], None)?;
        let id = Identity::load_or_create(&home.path().join("id"))?;
        let mut me = Me::join(&dir, &id, 1).await?;
        me.ticks(2)?;
        me.send(0, 0, CORE).await?;
        let said = me.look(None).await?.told.unwrap_or_default();
        assert_eq!(said.contains("保不住"), forgets, "{name}：{said}");
        me.up.handle.abort();
    }
    Ok(())
}
