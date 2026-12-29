//! 从 `authority` 根模块转出的辅助公共类型，保持 `mod.rs` 在行数上限内。

pub(crate) mod nearby_query;
pub use self::nearby_query::MAX_NEARBY_ENTRIES;
pub(crate) use self::nearby_query::NEARBY_REQUEST;

pub(crate) use super::cargo_query::CARGO_REQUEST;
pub use super::cargo_query::{decode_marks, encode_marks, MAX_MARKS};
pub use super::cart_codec::{decode_carts, encode_carts, MAX_CARTS};
pub(crate) use super::chest_query::CHEST_REQUEST;
pub use super::chest_query::{ChestSnapshot, MAX_CHEST_BYTES};
pub(crate) use super::death_query::DEATH_REQUEST;
pub use super::death_query::{DeathNotice, DEATH_NOTICE_LEN};
pub use super::decks::enemy_ships::{
    blueprints::BLUEPRINT_IDS as ENEMY_BLUEPRINT_IDS, EnemyShipSpec, EnemyShipView,
};
pub(crate) use super::decks_query::DECKS_REQUEST;
pub use super::decks_query::{DeckChange, DeckList, DeckPatch, DeckRing, MAX_DECK_BYTES};
pub(crate) use super::drops_query::DROPS_REQUEST;
pub use super::drops_query::{
    DropAsk, DropFeedEntry, DropFeedEvent, DropFrame, DropSpaceRef, DROP_ASK_LEN,
    DROP_EVENT_WINDOW_MS, DROP_FLAG_HAS_IMPACT, DROP_FLAG_HAS_SPACE, MAX_DROPS, MAX_DROP_EVENTS,
    MAX_DROP_FRAME, MAX_DROP_REMOVED,
};
pub use super::factory::SpilledFluid;
pub use super::factory_query::MachineSnapshot;
pub(crate) use super::gun_query::GUN_REQUEST;
pub use super::handoff::{JournalMetricsSnapshot, JournalRetentionConfig};
pub(crate) use super::mainline::MAINLINE_REQUEST;
pub use super::mainline::MAX_MAINLINE_BYTES;
pub use super::motion_query::MAX_MOTIONS;
pub(crate) use super::motion_query::MOTION_REQUEST;
pub use super::news::{News, Seen};
pub use super::quest::sync::MAX_QUEST_BYTES;
pub(crate) use super::quest::sync::QUEST_REQUEST;
pub(crate) use super::service::inspect::INSPECT_REQUEST;
pub use super::service::inspect::MAX_INSPECT_HISTORY;
pub use super::service::optrace::MAX_OP_RECORDS;
pub(crate) use super::service::optrace::OPTRACE_REQUEST;
pub use super::ship_codec::{decode_ships, encode_ships, MAX_SHIPS};
pub use super::vault_query::VaultSnapshot;
pub use super::vehicle_query::VEHICLE_RANGE;
pub(crate) use super::vehicle_query::{helm::HELM_REQUEST, VEHICLE_REQUEST};
pub(crate) use super::wildlife::REQUEST as WILDLIFE_REQUEST;
pub use super::wildlife::{WildActor, WildlifeClient, WildlifeLimits, WildlifeView};

pub use super::face_codec::{decode_faces, encode_faces, MAX_FACES};
pub use mw_actions::chain::ChainRules;
pub use mw_gun_deck::{GunAction, GunFrame, GunOrder, GunState, Shot, Strike};
pub use mw_mainline::{MainlineHudSnapshot, MainlineVictorySummary};
pub use mw_packs::quests::{Command as QuestCommand, Snapshot as QuestSnapshot};
pub use mw_packs::server::{
    Handled, PackActor, PackTx, PackWorld, PendingTx, ServerPack, ServerPacks,
};
pub use mw_packs::ActorKind;
