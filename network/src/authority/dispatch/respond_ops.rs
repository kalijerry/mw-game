//! 从 `dispatch` 拆出：`respond`。

use super::*;

pub(super) fn respond(st: &mut AuthorityState, req: SimRequest) {
    match req {
        SimRequest::Watch(watch) => watch.register(st),
        SimRequest::Mount(m) => m.apply(st),
        SimRequest::Read(query) => query.reply(st),
        SimRequest::Presence(query) => query.respond(st),
        SimRequest::SubscribePlayers(sub) => sub.respond(st),
        SimRequest::SetWardrobe(req) => req.respond(st),
        SimRequest::WardrobeSnapshot(req) => req.respond(st),
        SimRequest::Wildlife { query, reply } => {
            let _ = reply.send(super::super::wildlife::reply_for(st, query));
        }
        SimRequest::Stage(job) => job(st),
        SimRequest::SettleVillageRaid {
            victory_seq,
            victory_sim_ms,
            snapshot,
            reply,
        } => {
            let _ = reply.send(st.settle_village_raid(victory_seq, victory_sim_ms, &snapshot));
        }
        SimRequest::Tick(reply) => {
            let _ = reply.send(super::super::tick::tick(st));
        }
        SimRequest::Command {
            ticket,
            op,
            scope,
            raw,
            cmd,
            target,
            reply,
        } => {
            let res = super::super::exec_respawn::then_home(st, &ticket, &cmd, |st| {
                st.in_dim(&scope.dim, |st| {
                    let watched = optrace::begin(st, &ticket, op, &cmd);
                    let done = execute_command(st, &ticket, op, &scope, &raw, &cmd, target);
                    optrace::finish(st, watched, op, &done);
                    done.and_then(|r| refresh_publications(st).map(|_| r))
                })
                .and_then(|r| r)
            });
            let _ = reply.send(res);
        }
        SimRequest::ServerCommand {
            ticket,
            op,
            raw_line,
            cmd,
            reply,
        } => {
            let dim = command_dim(st, &ticket, &cmd);
            let res = st
                .in_dim(&dim, |st| {
                    execute_server_command(st, &ticket, op, &raw_line, &cmd)
                        .and_then(|r| refresh_publications(st).map(|_| r))
                })
                .and_then(|r| r);
            let _ = reply.send(res);
        }
        SimRequest::ChatSend {
            ticket,
            msg_id,
            kind,
            text,
            reply,
        } => {
            let res = st
                .grants
                .authorize_any(&ticket)
                .context("chat access denied")
                .and_then(|(player, _)| {
                    let now = st.server.started.elapsed().as_millis() as u64;
                    st.online.active_players.insert(player, now);
                    st.online.chat.send(player, msg_id, kind, text)
                });
            let _ = reply.send(res);
        }
        SimRequest::ChatPoll {
            ticket,
            since_seq,
            max_count,
            reply,
        } => {
            let res = st
                .grants
                .authorize_any(&ticket)
                .context("chat access denied")
                .map(|(player, _)| {
                    let now = st.server.started.elapsed().as_millis() as u64;
                    st.online.active_players.insert(player, now);
                    st.online.chat.poll_since(player, since_seq, max_count)
                });
            let _ = reply.send(res);
        }
        SimRequest::Save(dir, reply) => {
            let res = st.settle_temporary().and_then(|_| save_boundary(st, &dir));
            let _ = reply.send(res);
        }
        SimRequest::SaveBehind(request) => request.respond(st),
        SimRequest::SaveWritten(serial) => super::super::boundary_bg::written(st, serial),
        SimRequest::Backup(dir, stamp, keep, reply) => {
            let _ = reply.send(super::super::backup::run(st, &dir, stamp, keep));
        }
        SimRequest::Placements(reply) => {
            let count = st
                .world
                .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
                .map_or(0, |(_, s)| s.placements);
            let _ = reply.send(Ok(count));
        }
        SimRequest::ChainRules(rules) => st.server.srv_world.chain = rules,
        SimRequest::TakeSpilledFluids(reply) => {
            let _ = reply.send(Ok(super::super::factory::take_all_spilled_fluids(st)));
        }
        SimRequest::Roster(reply) => {
            let _ = reply.send(Ok(roster_snapshot(st)));
        }
        SimRequest::ChestQuery { ticket, pos, reply } => {
            // 容器按玩家当前所在维度读。
            let dim = issuer_dim(st, &ticket);
            let res = st
                .in_dim(&dim, |st| {
                    super::super::chest_query::answer(st, &ticket, pos)
                })
                .and_then(|r| r);
            let _ = reply.send(res);
        }
        SimRequest::NearbyStockQuery { ticket, reply } => {
            let dim = issuer_dim(st, &ticket);
            let res = st
                .in_dim(&dim, |st| {
                    super::super::exports::nearby_query::answer(st, &ticket)
                })
                .and_then(|r| r);
            let _ = reply.send(res);
        }
        SimRequest::DropsQuery { ticket, ask, reply } => {
            let dim = issuer_dim(st, &ticket);
            let res = st
                .in_dim(&dim, |st| {
                    super::super::drops_query::answer(st, &ticket, ask)
                })
                .and_then(|r| r);
            let _ = reply.send(res);
        }
        SimRequest::FactoryQuery { ticket, pos, reply } => {
            // 机器按玩家当前所在维度读。
            let dim = issuer_dim(st, &ticket);
            let res = st
                .in_dim(&dim, |st| {
                    super::super::factory_query::answer(st, &ticket, pos)
                })
                .and_then(|r| r);
            let _ = reply.send(res);
        }
        SimRequest::InspectQuery {
            ticket,
            target,
            reply,
        } => {
            let dim = issuer_dim(st, &ticket);
            let res = st
                .in_dim(&dim, |st| {
                    super::super::service::inspect::answer(st, &ticket, target)
                })
                .and_then(|r| r);
            let _ = reply.send(res);
        }
        SimRequest::VaultQuery(q) => q.respond(st),
        SimRequest::CargoQuery(q) => q.respond(st),
        SimRequest::DecksQuery(q) => q.respond(st),
        SimRequest::GunQuery(q) => q.respond(st),
        SimRequest::VehicleQuery(q) => q.respond(st),
        SimRequest::Far(q) => q.respond(st),
        SimRequest::FarWatch(q) => q.respond(st),
        SimRequest::Steer(q) => q.respond(st),
        SimRequest::MotionQuery(q) => q.respond(st),
        SimRequest::Quest {
            ticket,
            have,
            command,
            reply,
        } => {
            let done = super::super::quest::sync::answer(st, &ticket, have, command);
            let _ = reply.send(done);
        }
        SimRequest::MainlineQuery { ticket, reply } => {
            let _ = reply.send(super::super::mainline::sync::answer(st, &ticket));
        }
        SimRequest::DeathQuery {
            ticket,
            after,
            reply,
        } => {
            let res = st
                .grants
                .authorize_any(&ticket)
                .context("death notice access denied")
                .and_then(|(player, _)| {
                    let now = st.server.started.elapsed().as_millis() as u64;
                    st.online.active_players.insert(player, now);
                    st.ensure_player(player, &ticket, now)?;
                    use super::super::death_query::{answer, status};
                    Ok((answer(st, player, after), status(st, player)))
                });
            let _ = reply.send(res);
        }
        SimRequest::InvQuery { ticket, reply } => {
            let res = st
                .grants
                .authorize_any(&ticket)
                .context("inventory access denied")
                .and_then(|(player, _)| {
                    let now = st.server.started.elapsed().as_millis() as u64;
                    st.online.active_players.insert(player, now);
                    st.ensure_player(player, &ticket, now)?;
                    super::super::inv_query::snapshot(st, player)
                });
            let _ = reply.send(res);
        }
        SimRequest::RosterQuery { ticket, reply } => {
            let res = st
                .grants
                .authorize_any(&ticket)
                .context("roster access denied")
                .map(|(player, _)| {
                    let now = st.server.started.elapsed().as_millis() as u64;
                    st.online.active_players.insert(player, now);
                    roster_snapshot(st)
                });
            let _ = reply.send(res);
        }
    }
}
