//! 构造同一批合成玩家，调用两个现有后端，重开后逐名核对最终快照。

use super::Result;
use mw_items::{ItemRegistry, ItemStack, PlayerInv, PlayerProgress};
use mw_player_db::PlayerDb;
use mw_player_store::{
    BlobPlayers, LocalPlayers, Mode, PlayerState, PlayerStore, Respawn, MAIN_DIMENSION,
};
use mw_save::{ChunkStore, DirStore};
use mw_session::PlayerId;
use std::io;

pub(super) const REGISTERED: u64 = 4096;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Backend {
    Files,
    Database,
}

pub(super) struct Fixture {
    pub(super) items: ItemRegistry,
    seed: PlayerState,
}

impl Fixture {
    pub(super) fn new() -> Result<Self> {
        let items = ItemRegistry::from_json(
            r#"{"items":[
                {"key":"bench:stone","name":"石块","category":"block","max_stack":64},
                {"key":"bench:helmet","name":"头盔","category":"tool","max_stack":1,
                 "armor":{"slot":"head","defense":2,"toughness":1,"knockback_resistance_permille":50,"max_durability":20}}
            ]}"#,
        )?;
        let stone = items
            .id("bench:stone")
            .ok_or_else(|| io::Error::other("缺少样本物品"))?;
        let helmet = items
            .id("bench:helmet")
            .and_then(|id| items.damage_armor(ItemStack::new(id, 1), 6))
            .ok_or_else(|| io::Error::other("无法构造样本装备"))?;
        let mut inv = PlayerInv::new();
        for slot in 0..12 {
            inv.inv.set(slot, Some(ItemStack::new(stone, 32)));
        }
        inv.off.set(0, Some(ItemStack::new(stone, 8)));
        inv.armor.set(0, Some(helmet));
        let seed = PlayerState {
            player: PlayerId(0),
            revision: 1,
            position: [0.5, 80.0, 2.5],
            yaw: 0.5,
            pitch: 0.0,
            respawn: Some(Respawn {
                position: [1.5, 80.0, 1.5],
                bed: Some([1, 79, 1]),
            }),
            mode: Mode::Survival,
            inv,
            health: 17,
            air_ms: 12_000,
            diet: vec![1, 2],
            dimension: MAIN_DIMENSION.into(),
            at: vec![("bench:underground".into(), [2.5, -16.0, 3.5])],
            progress: PlayerProgress::default(),
            bound_chest: Default::default(),
            stats: Vec::new(),
            advancements: Vec::new(),
            journal_rev: None,
        };
        Ok(Self { items, seed })
    }

    fn state(&self, id: u64, revision: u64) -> PlayerState {
        let mut player = self.seed.clone();
        player.player = PlayerId(id);
        player.revision = revision;
        player.position[0] += id as f64;
        player.inv.selected = (revision % 9) as usize;
        player
    }

    pub(super) fn states(&self, count: u64, revision: u64) -> Vec<PlayerState> {
        (1..=count).map(|id| self.state(id, revision)).collect()
    }
}

pub(super) fn checkpoint(
    world: &mut DirStore,
    backend: Backend,
    items: &ItemRegistry,
    dirty: &[PlayerState],
) -> Result<()> {
    let base = world
        .generation()
        .ok_or_else(|| io::Error::other("缺少世界代"))?;
    world.begin_batch();
    match backend {
        Backend::Files => LocalPlayers::open(world, items)?.stage(base, dirty)?,
        Backend::Database => {
            let mut db = PlayerDb::open(world)?;
            BlobPlayers::open(world, items, &mut db)?.stage(base, dirty)?;
        }
    }
    world.flush()?;
    Ok(())
}

pub(super) fn verify(
    world: &mut DirStore,
    backend: Backend,
    fixture: &Fixture,
    active: u64,
    revision: u64,
) -> Result<()> {
    match backend {
        Backend::Files => verify_players(
            LocalPlayers::open(world, &fixture.items)?,
            fixture,
            active,
            revision,
        ),
        Backend::Database => {
            let mut db = PlayerDb::open(world)?;
            verify_players(
                BlobPlayers::open(world, &fixture.items, &mut db)?,
                fixture,
                active,
                revision,
            )
        }
    }
}

fn verify_players(
    players: impl PlayerStore,
    fixture: &Fixture,
    active: u64,
    revision: u64,
) -> Result<()> {
    for id in 1..=REGISTERED {
        let expected = fixture.state(id, if id <= active { revision } else { 1 });
        let actual = players.load(expected.player)?;
        if actual.as_ref() != Some(&expected) {
            return Err(io::Error::other(format!("玩家 {id} 的恢复快照不符")).into());
        }
    }
    if players.load(PlayerId(REGISTERED + 1))?.is_some() {
        return Err(io::Error::other("未登记玩家存在分片").into());
    }
    Ok(())
}
