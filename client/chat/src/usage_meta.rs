//! 斜杠命令逐参数元数据与本地化键表，供 [`crate::usage`] 查询。

/// 单个参数的元数据。
#[derive(Clone, Copy, Debug)]
pub struct ParamMeta {
    /// 参数名（用作 [`crate::usage::ArgHint::arg_name`] 与本地化键后缀）。
    pub name: &'static str,
    /// 用法串中用于定位高亮区间的精确片段。
    pub token: &'static str,
    /// 参数说明本地化键（`chat.arg.<命令>.<参数>`）。
    pub desc_key: &'static str,
    /// 是否接受后续任意多个词（不会触发“参数过多”）。
    pub variadic: bool,
}

/// 超出参数上限时的通用说明键。
pub const TOO_MANY_KEY: &str = "chat.arg.too_many";

/// `/forceload add` 在参数不足以区分半径与坐标时的提示键。
pub const FORCELOAD_ADD_KEY: &str = "chat.arg.forceload.add_args";

const fn p(name: &'static str, token: &'static str, desc_key: &'static str) -> ParamMeta {
    ParamMeta {
        name,
        token,
        desc_key,
        variadic: false,
    }
}

const fn pv(name: &'static str, token: &'static str, desc_key: &'static str) -> ParamMeta {
    ParamMeta {
        name,
        token,
        desc_key,
        variadic: true,
    }
}

/// 单分支（非多形态）命令的用法元数据。
#[derive(Clone, Copy, Debug)]
pub struct SimpleUsage {
    /// 命令标准名（与 [`crate::spec::SPECS`] 的 `name` 对应）。
    pub cmd: &'static str,
    /// 参数列表。
    pub params: &'static [ParamMeta],
}

const fn su(cmd: &'static str, params: &'static [ParamMeta]) -> SimpleUsage {
    SimpleUsage { cmd, params }
}

/// 可选的玩家名或选择器。
const fn player(desc_key: &'static str) -> ParamMeta {
    p("player", "[player]", desc_key)
}

const SETBLOCK_PARAMS: &[ParamMeta] = &[
    p("x", "<x>", "chat.arg.setblock.x"),
    p("y", "<y>", "chat.arg.setblock.y"),
    p("z", "<z>", "chat.arg.setblock.z"),
    p("block", "<block>", "chat.arg.setblock.block"),
];
const EDIT_PARAMS: &[ParamMeta] = &[
    p("subcmd", "<subcmd>", "chat.arg.edit.subcmd"),
    pv("args", "...", "chat.arg.edit.args"),
];

/// 所有单形态命令的参数表。
pub const SIMPLE_USAGE: &[SimpleUsage] = &[
    su(
        "help",
        &[p("command", "[command]", "chat.arg.help.command")],
    ),
    su(
        "gamemode",
        &[
            p("mode", "<survival|creative>", "chat.arg.gamemode.mode"),
            player("chat.arg.gamemode.player"),
        ],
    ),
    su("spawn", &[]),
    su("home", &[]),
    su("sethome", &[]),
    su(
        "weather",
        &[p(
            "weather",
            "<clear|rain|thunder|ns:path>",
            "chat.arg.weather.weather",
        )],
    ),
    su("setblock", SETBLOCK_PARAMS),
    su("clear", &[player("chat.arg.clear.player")]),
    su("fly", &[p("state", "[on|off]", "chat.arg.fly.state")]),
    su(
        "speed",
        &[p("value", "<0.1 to 10>", "chat.arg.speed.value")],
    ),
    su(
        "gravity",
        &[p("value", "[20|32]", "chat.arg.gravity.value")],
    ),
    su(
        "tntspeed",
        &[p("value", "<1 to 200>", "chat.arg.tntspeed.value")],
    ),
    su("pos", &[]),
    su("seed", &[]),
    su("cheats", &[p("state", "[on|off]", "chat.arg.cheats.state")]),
    su(
        "keepinventory",
        &[p("state", "[on|off]", "chat.arg.keepinventory.state")],
    ),
    su(
        "gamerule",
        &[
            p("rule", "<rule>", "chat.arg.gamerule.rule"),
            p("value", "[value]", "chat.arg.gamerule.value"),
        ],
    ),
    su("map", &[]),
    su(
        "minimap",
        &[p("state", "[on|off]", "chat.arg.minimap.state")],
    ),
    su("dock", &[p("number", "[number]", "chat.arg.dock.number")]),
    su("me", &[pv("action", "<action>", "chat.arg.me.action")]),
    su(
        "msg",
        &[
            p("player", "<player>", "chat.arg.msg.player"),
            pv("message", "<message>", "chat.arg.msg.message"),
        ],
    ),
    su(
        "teammsg",
        &[pv("message", "<message>", "chat.arg.teammsg.message")],
    ),
    su("friends", &[]),
    su("clearchat", &[]),
    su("kill", &[player("chat.arg.kill.player")]),
    su(
        "heal",
        &[
            player("chat.arg.heal.player"),
            p("amount", "[amount]", "chat.arg.heal.amount"),
        ],
    ),
    su("diet", &[]),
    su("ring", &[p("op", "[go|clear]", "chat.arg.ring.op")]),
    su(
        "vehicle",
        &[p(
            "kind",
            "[car|airship|boat|plane]",
            "chat.arg.vehicle.kind",
        )],
    ),
    su("dim", &[p("id", "[id]", "chat.arg.dim.id")]),
    su("spawnpoint", &[player("chat.arg.spawnpoint.player")]),
    su("edit", EDIT_PARAMS),
    su("shell", &[p("power", "[1-10]", "chat.arg.shell.power")]),
];

/// `/give` 带玩家与不带玩家的参数表。
pub const GIVE_WITH_TARGET: &[ParamMeta] = &[
    player("chat.arg.give.player"),
    p("item", "<item>", "chat.arg.give.item"),
    p("count", "[count]", "chat.arg.give.count"),
];
pub const GIVE_NO_TARGET: &[ParamMeta] = &[
    p("item", "<item>", "chat.arg.give.item"),
    p("count", "[count]", "chat.arg.give.count"),
];

/// `/tp` 各分支参数表。
pub const TP_TARGET: ParamMeta = player("chat.arg.tp.player");
pub const TP_COORDS: &[ParamMeta] = &[
    p("x", "<x>", "chat.arg.tp.x"),
    p("y", "<y>", "chat.arg.tp.y"),
    p("z", "<z>", "chat.arg.tp.z"),
];
pub const TP_SPAWN: &[ParamMeta] = &[p("preset", "spawn", "chat.arg.tp.preset")];
pub const TP_HOME: &[ParamMeta] = &[p("preset", "home", "chat.arg.tp.preset")];
pub const TP_WAYPOINT: &[ParamMeta] = &[pv("waypoint", "<waypoint>", "chat.arg.tp.waypoint")];

/// `/time` 各分支参数表。
pub const TIME_SET: &[ParamMeta] = &[
    p("sub", "set", "chat.arg.time.sub"),
    p("time", "<time>", "chat.arg.time.time"),
];
pub const TIME_ADD: &[ParamMeta] = &[
    p("sub", "add", "chat.arg.time.sub"),
    p("hours", "<hours>", "chat.arg.time.hours"),
];
pub const TIME_QUERY: &[ParamMeta] = &[p("sub", "query", "chat.arg.time.sub")];
pub const TIME_STOP: &[ParamMeta] = &[p("sub", "stop", "chat.arg.time.sub")];
pub const TIME_START: &[ParamMeta] = &[p("sub", "start", "chat.arg.time.sub")];

/// `/waypoint` 各分支参数表。
pub const WP_ADD: &[ParamMeta] = &[
    p("sub", "add", "chat.arg.waypoint.sub"),
    pv("name", "<name>", "chat.arg.waypoint.name"),
];
pub const WP_REMOVE: &[ParamMeta] = &[
    p("sub", "remove", "chat.arg.waypoint.sub"),
    pv("name", "<name>", "chat.arg.waypoint.name"),
];
pub const WP_LIST: &[ParamMeta] = &[p("sub", "list", "chat.arg.waypoint.sub")];

/// `/forceload` 各分支参数表。
pub const FL_LIST: &[ParamMeta] = &[p("sub", "list", "chat.arg.forceload.sub")];
pub const FL_QUERY: &[ParamMeta] = &[
    p("sub", "query", "chat.arg.forceload.sub"),
    p("cx", "[cx]", "chat.arg.forceload.cx"),
    p("cy", "[cy]", "chat.arg.forceload.cy"),
    p("cz", "[cz]", "chat.arg.forceload.cz"),
];
pub const FL_REMOVE_ALL: &[ParamMeta] = &[
    p("sub", "remove", "chat.arg.forceload.sub"),
    p("target", "all", "chat.arg.forceload.target"),
];
pub const FL_REMOVE_ANY: &[ParamMeta] = &[
    p("sub", "remove", "chat.arg.forceload.sub"),
    p("target", "[all|id|cx cy cz]", "chat.arg.forceload.target"),
];
pub const FL_REMOVE_AT: &[ParamMeta] = &[
    p("sub", "remove", "chat.arg.forceload.sub"),
    p("cx", "<cx>", "chat.arg.forceload.cx"),
    p("cy", "<cy>", "chat.arg.forceload.cy"),
    p("cz", "<cz>", "chat.arg.forceload.cz"),
];
pub const FL_ADD_SUB: ParamMeta = p("sub", "add", "chat.arg.forceload.sub");
pub const FL_ADD_AT: &[ParamMeta] = &[
    p("sub", "add", "chat.arg.forceload.sub"),
    p("cx", "<cx>", "chat.arg.forceload.cx"),
    p("cy", "<cy>", "chat.arg.forceload.cy"),
    p("cz", "<cz>", "chat.arg.forceload.cz"),
    p("rh", "[rh]", "chat.arg.forceload.rh"),
    p("rv", "[rv]", "chat.arg.forceload.rv"),
];

/// 按命令名查找单形态参数表。
pub fn simple_params(cmd: &str) -> Option<&'static [ParamMeta]> {
    SIMPLE_USAGE.iter().find(|u| u.cmd == cmd).map(|u| u.params)
}

/// 返回全部命令用到的 `chat.arg.*` 说明键，供一致性测试核对。
pub fn all_desc_keys() -> Vec<&'static str> {
    let mut keys = vec![TOO_MANY_KEY, FORCELOAD_ADD_KEY, TP_TARGET.desc_key];
    for entry in SIMPLE_USAGE {
        keys.extend(entry.params.iter().map(|m| m.desc_key));
    }
    let groups: &[&[ParamMeta]] = &[
        GIVE_WITH_TARGET,
        GIVE_NO_TARGET,
        TP_COORDS,
        TP_SPAWN,
        TP_HOME,
        TP_WAYPOINT,
        TIME_SET,
        TIME_ADD,
        TIME_QUERY,
        TIME_STOP,
        TIME_START,
        WP_ADD,
        WP_REMOVE,
        WP_LIST,
        FL_LIST,
        FL_QUERY,
        FL_REMOVE_ALL,
        FL_REMOVE_ANY,
        FL_REMOVE_AT,
        FL_ADD_AT,
    ];
    for g in groups {
        keys.extend(g.iter().map(|m| m.desc_key));
    }
    keys.sort_unstable();
    keys.dedup();
    keys
}
