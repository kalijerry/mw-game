//! 会话事件里只改游戏世界的那部分：区块、生物、载具、环、体征和位置校正。
//!
//! 界面、背包、窗口内容和命令回执归宿主自己处理，原样交回。桌面端和对照台架用同一份，
//! 免得台架漏装一样，测出来的就不是玩家看到的游戏。

use crate::scene::{remote_actor, scene_drop};
use mw_net::optrace::{Action, Event, Kind};
use mw_net::{Correction, DeckChange, NetSession, SessionEvent};
use mw_network::authority::VisiblePlayer;
use mw_play::VoxelGame;
use mw_world::BlockPos;
use std::time::Instant;

/// [`apply_world`] 处理完一个事件后，宿主还要接着做什么。
#[derive(Debug)]
// 每帧就地匹配完就丢，不成堆存放，装箱只会让各处多解一层。
#[allow(clippy::large_enum_variant)]
pub enum Applied {
    /// 全做完了。
    Done,
    /// 区块更新波及打开着的箱子，内容要重新问。
    BoxStale,
    /// 进了场，按服务端的上限收紧界面设置。
    Spawned,
    /// 换了维度，上一个维度的其他玩家作废。
    DimensionChanged,
    /// 看得见的其他玩家。
    Players {
        /// 其他玩家。
        players: Vec<VisiblePlayer>,
        /// 收包时刻。
        received: Instant,
    },
    /// 和世界无关，交给宿主。
    Left(SessionEvent),
}

/// 把事件装进游戏。`open_box` 是界面上打开着的箱子。
pub fn apply_world(
    game: &mut VoxelGame,
    session: &NetSession,
    event: SessionEvent,
    open_box: Option<BlockPos>,
) -> Applied {
    match event {
        SessionEvent::Spawn { feet } => {
            game.set_remote_sim_cap(session.server_sim_distance().map(u32::from));
            game.set_remote_far(
                session
                    .far_land()
                    .filter(|l| l.landscape.is_none())
                    .map(|l| (l.seed, l.version, l.flat)),
            );
            game.apply_remote_spawn_with_vel(feet, session.spawn_velocity());
            game.await_vehicles();
            return Applied::Spawned;
        }
        SessionEvent::ChunkUpdated {
            pos,
            revision,
            chunk,
            drops,
            spectacles,
        } => {
            game.set_remote_spectacles(pos, spectacles);
            let drops = drops.into_iter().map(scene_drop);
            let stale = game.apply_remote_scene_for_box(pos, revision, chunk, drops, open_box);
            note_edits(game, session);
            if stale {
                return Applied::BoxStale;
            }
        }
        SessionEvent::Bobbers { pos, bobbers } => {
            let views = bobbers
                .into_iter()
                .filter_map(|b| {
                    mw_play::BobberView::from_raw(
                        b.id,
                        b.owner,
                        b.pos_mm,
                        b.vel_mm_s,
                        b.state,
                        b.bite_at_ms,
                        b.trail_seed,
                        b.open_water,
                    )
                })
                .collect();
            game.set_remote_bobbers(pos, views);
        }
        SessionEvent::ActorDeaths(deaths) => game.note_remote_deaths(&deaths),
        SessionEvent::Wildlife(view) => {
            game.set_remote_time_frozen(view.frozen);
            game.apply_remote_wildlife(
                view.serial,
                view.revision,
                view.env,
                view.actors.into_iter().map(remote_actor),
            );
        }
        SessionEvent::SceneClearing => {
            game.suspend_remote();
            game.reset_remote_life();
        }
        SessionEvent::ChunkRevoked { pos } => game.revoke_remote_scene(pos),
        SessionEvent::DimensionChanged { scope } => {
            // 流式加载、网格、远端生物与预测随旧维度作废。
            game.enter_remote_dimension(&scope.dim);
            return Applied::DimensionChanged;
        }
        SessionEvent::Presence {
            correction,
            players,
            received,
            ..
        } => {
            if let Some(c) = &correction {
                correct(game, session, c);
            }
            return Applied::Players { players, received };
        }
        SessionEvent::Guns(frame) => game.apply_guns(frame),
        SessionEvent::Drops(f) => return crate::drops::apply_drop_frame(game, f, open_box),
        SessionEvent::Helm(tell) => game.apply_helm(&tell),
        SessionEvent::Vehicles(frame) => {
            session.refresh_chunks(game.apply_remote_vehicles(&frame));
        }
        #[cfg(feature = "factory")]
        SessionEvent::Motions(told) => game.tell_motions(&told),
        #[cfg(feature = "factory")]
        SessionEvent::PipeCargo(marks) => game.set_remote_marks(marks),
        SessionEvent::Village(data) => game.adopt_village(&data),
        SessionEvent::Progress(e) => game.adopt_enchant_progress(mw_play::RemoteEnchant {
            progress: e.progress,
            player: e.player,
            seed: e.seed,
        }),
        SessionEvent::DeckBlocks { space, change } => {
            let done = match &change {
                DeckChange::Whole(all) => game.apply_remote_deck_blocks(space, all),
                DeckChange::Cells(cells) => game.apply_remote_deck_cells(space, cells),
            };
            if let Err(e) = done {
                eprintln!("{space} 号环的方块读不出：{e}");
            }
        }
        SessionEvent::Decks { list, received } => {
            let decks = mw_play::RemoteDecks {
                now_ms: list.now_ms,
                received,
                rings: list.rings.into_iter().map(|r| (r.key, r.note)).collect(),
                forges: list.forges,
                towers: list.towers,
            };
            if let Err(e) = game.apply_remote_decks(&decks) {
                eprintln!("附近的环放不上：{e}");
            }
        }
        SessionEvent::Fuses(fuses) => game.set_remote_fuses(&fuses),
        SessionEvent::Vitals { text } => game.apply_remote_status(&text),
        SessionEvent::Mainline { snapshot, summary } => {
            game.apply_remote_mainline(
                mw_play::MainlineSnapshotInput {
                    act: snapshot.act,
                    sanctum_hint: snapshot.sanctum_hint,
                    pedestals_lit: snapshot.pedestals_lit,
                    boss_active: snapshot.boss_active,
                    boss_hp: snapshot.boss_hp,
                    boss_max_hp: snapshot.boss_max_hp,
                    crystals_alive: snapshot.crystals_alive,
                    victory: snapshot.victory,
                },
                summary.map(|s| mw_play::MainlineVictorySummary {
                    clear_ms: s.clear_ms,
                    death_count: s.death_count,
                    clear_count: s.clear_count,
                }),
            );
        }
        other => return Applied::Left(other),
    }
    Applied::Done
}

/// 把改块预测的结局记进操作追踪：权威画面装上了，或撤销了。
pub fn note_edits(game: &mut VoxelGame, session: &NetSession) {
    let ends = game.take_edit_ends();
    let log = session.ops();
    if !log.enabled() {
        return;
    }
    for (key, rolled_back) in ends {
        let kind = if rolled_back {
            Kind::Rollback
        } else {
            Kind::Effect
        };
        log.record(Event::new(kind, key.get(), Action::Other));
    }
}

/// 服务端改了本机位置：换到它承认的地方，把之后走的路重走一遍，再把实际走到的位置交回会话。
pub fn correct(game: &mut VoxelGame, session: &NetSession, c: &Correction) {
    match c.pose.aboard {
        Some(a) => game.correct_position(c.pose.feet, Some((a.space, a.feet))),
        None => session.retrace(&game.replay_walk(c.pose.feet, &c.after)),
    }
}
