//! 实时权威服务端斜杠命令通道（`MWX1`）的解析、权限映射、回执编解码与受控状态。

use super::grants::CommandPerm;
use super::policy::BlastAccess;
use super::srv_cmd_admin::{
    parse_ban, parse_explosives, parse_kick, parse_unban, parse_whitelist, WhitelistOp,
};
use super::srv_cmd_parse::{
    parse_difficulty, parse_dim, parse_dock, parse_give, parse_kill, parse_locate, parse_setblock,
    parse_time, parse_tp, parse_waypoint, parse_weather,
};
use anyhow::{bail, ensure, Context, Result};
use mw_coord::{coord, Coord};
use mw_session::PlayerId;
use mw_world::ChunkPos;
pub(super) mod extra;
pub(super) mod gamerule;
#[cfg(test)]
mod gamerule_tests;
pub(super) mod give_tags;
pub(super) mod hold;
pub(super) mod msg;
pub(super) mod quests;
mod receipt;
#[cfg(test)]
mod spectate_tests;
pub(super) mod summon;
pub(super) mod target;
#[cfg(test)]
mod world_opts_tests;
pub use receipt::{ServerCommandOutcome, ServerCommandReceipt};
pub use target::{Destination, Target};
pub(crate) const SERVER_CMD_REQUEST: &[u8; 4] = b"MWX1";

/// 命令行最大字节数。
pub const MAX_SERVER_CMD_LEN: usize = 4096;

/// `/time` 子操作。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ServerTimeOp {
    /// 设置为 0..24 小时制时间。
    Set(f32),
    /// 向后拨动若干小时。
    Add(f32),
    /// 查询当前服务端时间与冻结状态。
    Query,
    /// 冻结或恢复时间流逝。
    Freeze(bool),
}

/// 服务端已解析的斜杠命令。
#[derive(Clone, Debug, PartialEq)]
pub enum ServerCommand {
    /// 在指定世界方块坐标放置或替换方块。
    SetBlock {
        /// 目标世界坐标 `[x, y, z]`。
        pos: [Coord; 3],
        /// 稳定方块名（如 `"base:stone"`）。
        block: String,
    },
    /// 发放物品。
    Give {
        /// 稳定物品名。
        item: String,
        /// 数量（`1..=4096`）。
        count: u32,
        /// 铭刻。
        ench: Option<Vec<u8>>,
        /// 附加白名单标签（`can_destroy` / `can_place_on`）。
        access: Vec<(String, Vec<u8>)>,
    },
    /// 旁观者一键传送至指定在线玩家（仅限 `Mode::Spectator` 传自己）。
    SpectateTp {
        /// 目标玩家名或 `#编号`。
        target: String,
    },
    /// 传送至绝对世界坐标（更新服务端权威位置状态）。
    Tp {
        /// 目标世界坐标 `[x, y, z]`。
        pos: [f64; 3],
    },
    /// 查询或修改服务端时间状态。
    Time(ServerTimeOp),
    /// 设置服务端天气标识。
    Weather(String),
    /// 把发令玩家切到另一个已挂载的维度，背包与坐标随身。
    Dim {
        /// 目标维度标识，如 `base:overworld`。
        dim: String,
    },
    /// 管理员踢出在线玩家。
    Kick {
        /// 目标已验玩家编号。
        target: PlayerId,
        /// 可选踢出原因。
        reason: String,
    },
    /// 管理员封禁玩家（立即踢出并拒绝后续请求与重连）。
    Ban {
        /// 目标已验玩家编号。
        target: PlayerId,
        /// 可选封禁原因。
        reason: String,
    },
    /// 管理员解除玩家封禁。
    Unban {
        /// 目标已验玩家编号。
        target: PlayerId,
    },
    /// 管理员管理白名单开关与成员。
    Whitelist(WhitelistOp),
    /// 管理员设置谁能摆放和点燃炸药。
    Explosives(BlastAccess),
    /// 让发令玩家自己立即死亡：体征域判死，生存模式在同一次提交里放遗物箱并搬走背包。
    /// 同一操作号重试得到原回执，不再执行。需要 `give` 级权限。
    Kill,
    /// 个人路标命令，参数原样交给路标域（子命令在解析时核对）。只改发令玩家自己的路标。
    Waypoint(String),
    /// 列出巨构停靠点，带序号时传送过去。与个人路标同样的权限。
    Dock(Option<u32>),
    /// 领地与队伍命令（`/claim`、`/unclaim`、`/team`），规范化后交给领地域。
    Claim(String),
    /// 门网络命令（`/gate`）；`write` 为真时需要创造/作弊或管理员权限。
    Gate {
        /// 规范化后交给 `base:gates` 的命令文本。
        line: String,
        /// 是否修改门网络状态（只读查询为 `false`）。
        write: bool,
    },
    /// 为发令玩家生成网页控制台配对码，回执消息里带码。需要 `web` 权限。
    WebPair,
    /// 创造、调试与回家指令，语法在 `mw-cheats`。
    Cheat(mw_cheats::Cheat),
    /// 对指定玩家执行的指令（`/give 玩家 …`、`/gamemode 模式 玩家` 等）。
    For {
        /// 指令作用在谁身上。
        who: Target,
        /// 原指令。
        cmd: Box<ServerCommand>,
    },
    /// 把玩家传到另一名玩家、路标或坐标（`/tp` 除自己到坐标以外的写法）。
    TpTo {
        /// 传谁。
        who: Target,
        /// 传到哪里。
        to: Destination,
    },
    /// 执行受权限保护的体素区域雕刻命令（`//<subcmd>`、`/edit <subcmd>` 或 `/sculpt <subcmd>`）。
    Sculpt {
        /// 规范化后的子命令参数。
        args: Vec<String>,
    },
    /// 管理员强制加载票命令（`/forceload add|remove|list|query`）。
    Forceload(super::srv_cmd_forceload::ForceloadCmd),
    /// 生成一只生物。
    Summon(summon::SummonCmd),
    /// 沿视线朝载具打一发穿甲弹，参数是威力 1–10。
    Shell(u8),
    /// 停住、继续或单步推进整个世界。
    Tick(hold::TickOp),
    /// 重读或导出任务书。
    Quests(quests::QuestsOp),
    /// 按世界种子确定性定位结构（终境圣所或自然小村）。
    Locate(mw_cheats::LocateTarget),
    /// 查询或设置服务端世界难度。
    Difficulty(Option<mw_cheats::Difficulty>),
    /// 查询或修改持久化游戏规则。
    Gamerule {
        /// 规范规则名（来自 `mw_cheats::RULE_SPECS`）。
        rule: &'static str,
        /// `None` 为查询，`Some` 为新取值。
        value: Option<mw_cheats::RuleValue>,
    },
    /// 向指定在线玩家发送私聊消息（`/msg`、`/tell`、`/whisper`、`/w`）。
    Msg {
        /// 目标玩家名或 `#编号`。
        target: String,
        /// 私聊正文。
        text: String,
    },
    /// 向所在队伍成员发送队伍消息（`/teammsg`、`/tm`）。
    TeamMsg {
        /// 队伍消息正文。
        text: String,
    },
}

impl ServerCommand {
    /// 解析一条斜杠命令文本（允许省略前导 `/`），拒绝未知命令与越界参数。
    pub fn parse(line: &str) -> Result<Self> {
        ensure!(
            !line.is_empty() && line.len() <= MAX_SERVER_CMD_LEN,
            "command length out of range"
        );
        let body = line.trim();
        if let Some(rest) = body.strip_prefix("//") {
            let args = rest.split_ascii_whitespace().map(str::to_owned).collect();
            return Ok(Self::Sculpt { args });
        }
        let body = body.strip_prefix('/').unwrap_or(body);
        ensure!(!body.is_empty(), "empty command");
        let parts: Vec<&str> = body.split_ascii_whitespace().collect();
        let name = parts[0].to_ascii_lowercase();
        if let Some(targeted) = target::parse(&name, &parts[1..]) {
            return targeted;
        }
        if let Some(cheat) = mw_cheats::Cheat::parse(&name, &parts[1..]) {
            let cheat = cheat.with_context(|| format!("bad arguments for /{name}"))?;
            return Ok(Self::Cheat(cheat));
        }
        match name.as_str() {
            "setblock" => parse_setblock(&parts[1..]),
            "give" => parse_give(&parts[1..]),
            "tp" => parse_tp(&parts[1..]),
            "time" => parse_time(&parts[1..]),
            "weather" => parse_weather(&parts[1..]),
            "dim" => parse_dim(&parts[1..]),
            "kick" => parse_kick(&parts[1..]),
            "ban" => parse_ban(&parts[1..]),
            "unban" => parse_unban(&parts[1..]),
            "whitelist" => parse_whitelist(&parts[1..]),
            "explosives" => parse_explosives(&parts[1..]),
            "kill" => parse_kill(&parts[1..]),
            "waypoint" => parse_waypoint(&parts[1..]),
            "dock" => parse_dock(&parts[1..]),
            "claim" | "unclaim" => super::claims::parse_claim(parts[0], &parts[1..]),
            "team" => super::claims::parse_team(&parts[1..]),
            "gate" => super::pack_wire::gates::parse(&parts[1..]),
            "webpair" => {
                ensure!(parts.len() == 1, "usage: /webpair");
                Ok(Self::WebPair)
            }
            "edit" | "sculpt" => Ok(Self::Sculpt {
                args: parts[1..].iter().map(|s| (*s).to_owned()).collect(),
            }),
            "forceload" => super::srv_cmd_forceload::parse_forceload(&parts[1..]),
            "tick" => hold::parse(&parts[1..]),
            "quests" => quests::parse(&parts[1..]),
            "summon" => summon::parse(&parts[1..]),
            "shell" => extra::parse_shell(&parts[1..]),
            "locate" => parse_locate(&parts[1..]),
            "difficulty" => parse_difficulty(&parts[1..]),
            "spectatetp" => give_tags::parse_spectatetp(&parts[1..]),
            "gamerule" => gamerule::parse(&parts[1..]),
            "msg" | "tell" | "whisper" | "w" => msg::parse_msg(&parts[1..]),
            "teammsg" | "tm" => msg::parse_teammsg(&parts[1..]),
            other => bail!("unknown server command: {other}"),
        }
    }

    /// 返回执行该命令所需的最小权限项。
    pub fn required_perm(&self) -> CommandPerm {
        match self {
            Self::SetBlock { .. } => CommandPerm::SetBlock,
            Self::Give { .. } | Self::Kill => CommandPerm::Give,
            Self::Tp { .. } | Self::TpTo { .. } => CommandPerm::Tp,
            Self::For { cmd, .. } => cmd.required_perm(),
            Self::Cheat(c) if c.privileged() => CommandPerm::Creative,
            Self::Cheat(_) | Self::Tick(_) | Self::Quests(_) => CommandPerm::Player,
            Self::Locate(_)
            | Self::Difficulty(None)
            | Self::Gamerule { value: None, .. }
            | Self::Msg { .. }
            | Self::TeamMsg { .. }
            | Self::SpectateTp { .. } => CommandPerm::Player,
            Self::Summon(_) | Self::Difficulty(Some(_)) | Self::Gamerule { value: Some(_), .. } => {
                CommandPerm::Creative
            }
            Self::Shell(_) => CommandPerm::Creative,
            Self::Waypoint(_) | Self::Dock(_) => CommandPerm::Waypoint,
            Self::Claim(_) => CommandPerm::Claim,
            Self::Gate { write: true, .. } => CommandPerm::Creative,
            Self::Gate { write: false, .. } => CommandPerm::Player,
            Self::Time(_) => CommandPerm::Time,
            Self::Weather(_) => CommandPerm::Weather,
            Self::Dim { .. } => CommandPerm::Dim,
            Self::WebPair => CommandPerm::Web,
            Self::Sculpt { .. } => CommandPerm::Sculpt,
            Self::Kick { .. }
            | Self::Ban { .. }
            | Self::Unban { .. }
            | Self::Whitelist(_)
            | Self::Explosives(_) => CommandPerm::Admin,
            Self::Forceload(_) => CommandPerm::Forceload,
        }
    }

    /// 若命令作用在具体区块（如 `/setblock`），返回对应区块坐标供写权限二次校验。
    pub fn target_chunk(&self) -> Option<ChunkPos> {
        match self {
            Self::SetBlock { pos, .. } => Some(ChunkPos::new(
                pos[0].div_euclid(coord(mw_world::CHUNK_SIZE)),
                pos[1].div_euclid(coord(mw_world::CHUNK_SIZE)),
                pos[2].div_euclid(coord(mw_world::CHUNK_SIZE)),
            )),
            _ => None,
        }
    }
}
