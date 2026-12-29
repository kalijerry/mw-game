//! 音符盒乐器与生物头颅音色枚举：16 种基础乐器加 4 档氧化铜号角，以及 9 种生物叫声。

/// 音符盒乐器音色：16 种基础乐器加 4 档氧化状态的铜号角，共 20 种独立合成音色。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NoteInstrument {
    /// 竖琴（默认、泥土、草地等）。
    Harp,
    /// 贝斯（木头类）。
    Bass,
    /// 底鼓（岩石、砖石、砂岩等）。
    BaseDrum,
    /// 小军鼓（沙子、砂砾、粉砂等）。
    Snare,
    /// 踩镲（玻璃、水晶、灯具等）。
    Hat,
    /// 钟（金块）。
    Bell,
    /// 长笛（黏土、陶土、泥巴）。
    Flute,
    /// 风铃（冰、浮冰、蓝冰）。
    Chime,
    /// 吉他（布料、毛毯、地毯）。
    Guitar,
    /// 木琴（骨块、化石、贝壳）。
    Xylophone,
    /// 钢片琴（铁块、钢块、锻砧）。
    IronXylophone,
    /// 牛铃（魂沙、魂土）。
    CowBell,
    /// 低音长管（瓜类、木桶）。
    Didgeridoo,
    /// 芯片电子（深晶、翡翠、信号芯片等）。
    Bit,
    /// 班卓（干草、麦秆、芦苇、竹子）。
    Banjo,
    /// 电钢（萤光石、青铜块、信标等）。
    Pling,
    /// 铜号角：按 0（未氧化）..=3（完全氧化）呈现 4 档不同音色韵味。
    CopperHorn(u8),
}

impl NoteInstrument {
    /// 全部 20 种乐器音色，顺序固定。
    pub const ALL: [Self; 20] = [
        Self::Harp,
        Self::Bass,
        Self::BaseDrum,
        Self::Snare,
        Self::Hat,
        Self::Bell,
        Self::Flute,
        Self::Chime,
        Self::Guitar,
        Self::Xylophone,
        Self::IronXylophone,
        Self::CowBell,
        Self::Didgeridoo,
        Self::Bit,
        Self::Banjo,
        Self::Pling,
        Self::CopperHorn(0),
        Self::CopperHorn(1),
        Self::CopperHorn(2),
        Self::CopperHorn(3),
    ];

    /// 返回稳定短键名（用于音效 ID `base:note.<key>` 与联机同步）。
    pub const fn key(self) -> &'static str {
        match self {
            Self::Harp => "harp",
            Self::Bass => "bass",
            Self::BaseDrum => "basedrum",
            Self::Snare => "snare",
            Self::Hat => "hat",
            Self::Bell => "bell",
            Self::Flute => "flute",
            Self::Chime => "chime",
            Self::Guitar => "guitar",
            Self::Xylophone => "xylophone",
            Self::IronXylophone => "iron_xylophone",
            Self::CowBell => "cow_bell",
            Self::Didgeridoo => "didgeridoo",
            Self::Bit => "bit",
            Self::Banjo => "banjo",
            Self::Pling => "pling",
            Self::CopperHorn(0) => "copper_horn_0",
            Self::CopperHorn(1) => "copper_horn_1",
            Self::CopperHorn(2) => "copper_horn_2",
            Self::CopperHorn(_) => "copper_horn_3",
        }
    }

    /// 按短键名解析乐器音色。
    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|i| i.key() == key)
    }

    /// 若为铜号角，返回氧化档位 `0..=3`。
    pub const fn oxidation(self) -> Option<u8> {
        match self {
            Self::CopperHorn(stage) => Some(if stage > 3 { 3 } else { stage }),
            _ => None,
        }
    }
}

/// 音符盒正上方生物头颅触发的特征叫声。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HeadVoice {
    /// 界核守卫（`sanctum_trophy` 或守卫头颅）。
    Warden,
    /// 裂隙哨卫。
    Sentinel,
    /// 游荡者。
    Wanderer,
    /// 电击者。
    Shocker,
    /// 闪烁者。
    Blinker,
    /// 爬行者。
    Crawler,
    /// 滑翔者。
    Glider,
    /// 聚落村民。
    Villager,
    /// 其他生物头颅或战利品。
    Generic,
}

impl HeadVoice {
    /// 全部 9 种生物头颅叫声，顺序固定。
    pub const ALL: [Self; 9] = [
        Self::Warden,
        Self::Sentinel,
        Self::Wanderer,
        Self::Shocker,
        Self::Blinker,
        Self::Crawler,
        Self::Glider,
        Self::Villager,
        Self::Generic,
    ];

    /// 返回稳定短键名（用于音效 ID `base:note.<key>` 与联机同步）。
    pub const fn key(self) -> &'static str {
        match self {
            Self::Warden => "mob_warden",
            Self::Sentinel => "mob_sentinel",
            Self::Wanderer => "mob_wanderer",
            Self::Shocker => "mob_shocker",
            Self::Blinker => "mob_blinker",
            Self::Crawler => "mob_crawler",
            Self::Glider => "mob_glider",
            Self::Villager => "mob_villager",
            Self::Generic => "mob_generic",
        }
    }

    /// 按短键名解析生物头颅叫声。
    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|h| h.key() == key)
    }
}

/// 音符盒最终发声内容：乐器音色或生物头颅叫声。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NoteVoice {
    /// 由正下方方块材质决定的乐器音色。
    Instrument(NoteInstrument),
    /// 由正上方生物头颅决定的生物叫声。
    Head(HeadVoice),
}

impl NoteVoice {
    /// 返回稳定短键名。
    pub const fn key(self) -> &'static str {
        match self {
            Self::Instrument(i) => i.key(),
            Self::Head(h) => h.key(),
        }
    }

    /// 返回规范化命名空间音效 ID。
    pub fn sound_id(self) -> String {
        format!("base:note.{}", self.key())
    }

    /// 是否为生物头颅叫声。
    pub const fn is_head(self) -> bool {
        matches!(self, Self::Head(_))
    }

    /// 按短键名解析音色或头颅叫声。
    pub fn from_key(key: &str) -> Option<Self> {
        NoteInstrument::from_key(key)
            .map(Self::Instrument)
            .or_else(|| HeadVoice::from_key(key).map(Self::Head))
    }
}
