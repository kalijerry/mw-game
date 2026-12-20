//! 实时权威服务端内核、幂等命令协议与无图形客户端连接库。
#![deny(missing_docs)]

pub(crate) const INTEREST_REQUEST: &[u8; 4] = b"MWI1";
mod boundary;
mod chat;
pub(crate) use chat::CHAT_REQUEST;
pub use chat::{ChatLine, ChatReply, ChatStatus};
mod client;
mod command;
mod exec;
mod grants;
mod pool;
mod presence;
mod publish;
pub use mw_wire::{PlayerMove, PlayerPose, Presence, VisiblePlayer};
pub(crate) use presence::PRESENCE_REQUEST;
mod queue;
mod recovery;
mod roster;
mod service;
mod spawn;
mod state;
mod terrain;
mod wildlife;

pub(crate) use wildlife::REQUEST as WILDLIFE_REQUEST;
pub use wildlife::{WildActor, WildlifeClient, WildlifeLimits, WildlifeView};

pub use client::LiveClient;
pub(crate) use command::CMD_REQUEST;
pub use command::{AuthorityCommand, CommandReceipt};
pub use grants::{hash_ticket, AuthorityGrants, TicketDigest};
pub use recovery::{CommandOutcome, Spawn};
pub(crate) use recovery::{QUERY_REQUEST, SPAWN_REQUEST};
pub(crate) use roster::ROSTER_REQUEST;
pub use roster::{RosterSnapshot, MAX_ROSTER_PLAYERS};
pub use service::{AuthorityConfig, AuthorityService};
pub use terrain::{TerrainModule, TerrainSnapshot, TerrainSystem, TERRAIN_ID};
