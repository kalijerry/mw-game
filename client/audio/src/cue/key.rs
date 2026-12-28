//! 从 `cue` 拆出：`key`、`id`、`category` 等。

use super::*;

impl Sound {
    /// 资源包里的音效名，如 `step.stone`。
    pub fn key(self) -> String {
        match self {
            Self::Step(s) => format!("step.{}", s.key()),
            Self::Dig(s) => format!("dig.{}", s.key()),
            Self::Break(s) => format!("break.{}", s.key()),
            Self::Place(s) => format!("place.{}", s.key()),
            Self::Land => "land".into(),
            Self::Splash => "splash".into(),
            Self::SplashOut => "splash_out".into(),
            Self::Swim => "swim".into(),
            Self::Hurt => "hurt".into(),
            Self::Drown => "drown".into(),
            Self::Death => "death".into(),
            Self::Eat => "eat".into(),
            Self::Click => "click".into(),
            Self::ClickBack => "click.back".into(),
            Self::ClickTab => "click.tab".into(),
            Self::ClickToggle => "click.toggle".into(),
            Self::ClickDenied => "click.denied".into(),
            Self::ClickTick => "click.tick".into(),
            Self::Rain => "rain".into(),
            Self::Thunder => "thunder".into(),
            Self::Horn => "horn".into(),
            Self::Bell => "bell".into(),
            Self::Turbine => "turbine".into(),
            Self::Machine(noise) => format!("machine.{}", noise.key()),
            Self::Blast => "blast.near".into(),
            Self::BlastFar => "blast.far".into(),
        }
    }

    /// 规范化的命名空间音效 ID，如 `base:step.stone`。
    pub fn id(self) -> String {
        format!("base:{}", self.key())
    }

    /// 混音分类，分别有自己的音量。
    pub fn category(self) -> crate::Category {
        match self {
            Self::Step(_) | Self::Land | Self::Splash | Self::SplashOut | Self::Swim => {
                crate::Category::Movement
            }
            Self::Dig(_)
            | Self::Break(_)
            | Self::Place(_)
            | Self::Horn
            | Self::Bell
            | Self::Turbine
            | Self::Machine(_)
            | Self::Blast
            | Self::BlastFar => crate::Category::Blocks,
            Self::Hurt | Self::Drown | Self::Death | Self::Eat => crate::Category::Player,
            Self::Click
            | Self::ClickBack
            | Self::ClickTab
            | Self::ClickToggle
            | Self::ClickDenied
            | Self::ClickTick => crate::Category::Ui,
            Self::Rain | Self::Thunder => crate::Category::Ambient,
        }
    }

    /// 对应的六通道混音分类。
    pub fn channel(self) -> crate::Channel {
        self.category().channel()
    }
}

impl Cue {
    pub fn new(sound: Sound) -> Self {
        Self {
            sound,
            at: None,
            volume: 1.0,
            pitch: 1.0,
        }
    }

    pub fn at(mut self, at: [f64; 3]) -> Self {
        self.at = Some(at);
        self
    }

    pub fn volume(mut self, v: f32) -> Self {
        self.volume = v;
        self
    }

    pub fn pitch(mut self, p: f32) -> Self {
        self.pitch = p;
        self
    }
}
