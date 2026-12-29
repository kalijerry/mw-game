//! 指令与一行文本互转。

use crate::{Cheat, Difficulty, GameMode, LocateTarget, RingCmd, SPEED_RANGE, TNT_SPEED_RANGE};
use mw_vehicle_plan::PLANS;

impl Difficulty {
    /// 从难度单词解析（忽略大小写）。
    #[must_use]
    pub fn from_word(word: &str) -> Option<Self> {
        match word.to_ascii_lowercase().as_str() {
            "peaceful" => Some(Self::Peaceful),
            "easy" => Some(Self::Easy),
            "normal" => Some(Self::Normal),
            "hard" => Some(Self::Hard),
            _ => None,
        }
    }

    /// 解析 `/difficulty` 参数：`Some(None)` 表示查询当前难度，`None` 表示参数非法。
    #[must_use]
    pub fn parse_args(args: &[&str]) -> Option<Option<Self>> {
        match args {
            [] => Some(None),
            [word] => Self::from_word(word).map(Some),
            _ => None,
        }
    }
}

impl LocateTarget {
    /// 从目标单词解析（忽略大小写）。
    #[must_use]
    pub fn from_word(word: &str) -> Option<Self> {
        match word.to_ascii_lowercase().as_str() {
            "sanctum" => Some(Self::Sanctum),
            "village" => Some(Self::Village),
            _ => None,
        }
    }

    /// 解析 `/locate` 参数。
    #[must_use]
    pub fn parse_args(args: &[&str]) -> Option<Self> {
        match args {
            [word] => Self::from_word(word),
            _ => None,
        }
    }
}

fn switch(word: &str) -> Option<bool> {
    match word {
        "on" | "true" => Some(true),
        "off" | "false" => Some(false),
        _ => None,
    }
}

fn toggle(args: &[&str]) -> Option<Option<bool>> {
    match args {
        [] => Some(None),
        [w] => switch(w).map(Some),
        _ => None,
    }
}

impl Cheat {
    /// 按指令名和参数解析。`None` 表示不是本包的指令；`Some(None)` 表示参数不对。
    #[must_use]
    pub fn parse(name: &str, args: &[&str]) -> Option<Option<Self>> {
        let bare = |c: Self| args.is_empty().then_some(c);
        Some(match name {
            "gamemode" | "gm" => match args {
                [word] => GameMode::from_word(word).map(Self::Gamemode),
                _ => None,
            },
            "fly" => toggle(args).map(Self::Fly),
            "speed" => match args {
                [v] => v
                    .parse()
                    .ok()
                    .filter(|k| SPEED_RANGE.contains(k))
                    .map(Self::Speed),
                _ => None,
            },
            "gravity" => match args {
                [] => Some(Self::Gravity(None)),
                ["20"] => Some(Self::Gravity(Some(false))),
                ["32"] => Some(Self::Gravity(Some(true))),
                _ => None,
            },
            "tntspeed" => match args {
                [v] => v
                    .parse()
                    .ok()
                    .filter(|n| TNT_SPEED_RANGE.contains(n))
                    .map(Self::TntSpeed),
                _ => None,
            },
            "clear" => bare(Self::Clear),
            "heal" => match args {
                [] => Some(Self::Heal(None)),
                [v] => v
                    .parse()
                    .ok()
                    .filter(|n| *n > 0)
                    .map(|n| Self::Heal(Some(n))),
                _ => None,
            },
            "spawnpoint" | "setspawn" => bare(Self::Spawnpoint),
            "sethome" => bare(Self::SetHome),
            "home" => bare(Self::Home),
            "spawn" => bare(Self::Spawn),
            "cheats" => toggle(args).map(Self::Cheats),
            "seed" => bare(Self::Seed),
            "diet" => bare(Self::Diet),
            "keepinventory" => toggle(args).map(Self::KeepInventory),
            "hunger" => bare(Self::Hunger),
            "vehicle" => match args {
                [k] => PLANS
                    .into_iter()
                    .find(|p| p.eq_ignore_ascii_case(k))
                    .map(Self::Vehicle),
                _ => None,
            },
            "ring" => match args {
                [] => Some(Self::Ring(RingCmd::Build)),
                ["clear"] => Some(Self::Ring(RingCmd::Clear)),
                _ => None,
            },
            _ => return None,
        })
    }

    /// 写成一行指令，[`Cheat::parse`] 能原样读回。
    #[must_use]
    pub fn line(&self) -> String {
        let name = self.name();
        let on_off = |on: bool| if on { "on" } else { "off" };
        let arg = match *self {
            Self::Gamemode(m) => Some(m.word().to_owned()),
            Self::Fly(v) | Self::Cheats(v) | Self::KeepInventory(v) => {
                v.map(|on| on_off(on).to_owned())
            }
            Self::Speed(k) => Some(k.to_string()),
            Self::Gravity(v) => v.map(|old| if old { "32" } else { "20" }.to_owned()),
            Self::TntSpeed(n) => Some(n.to_string()),
            Self::Heal(n) => n.map(|n| n.to_string()),
            Self::Vehicle(k) => Some(k.to_owned()),
            Self::Ring(RingCmd::Clear) => Some("clear".to_owned()),
            _ => None,
        };
        match arg {
            Some(a) => format!("/{name} {a}"),
            None => format!("/{name}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(line: &str) -> Option<Option<Cheat>> {
        let mut words = line.trim_start_matches('/').split_ascii_whitespace();
        let name = words.next()?;
        Cheat::parse(name, &words.collect::<Vec<_>>())
    }

    #[test]
    fn every_line_reads_back() {
        let all = [
            Cheat::Gamemode(GameMode::Creative),
            Cheat::Gamemode(GameMode::Adventure),
            Cheat::Gamemode(GameMode::Spectator),
            Cheat::Fly(Some(true)),
            Cheat::Speed(2.5),
            Cheat::Gravity(Some(true)),
            Cheat::TntSpeed(40),
            Cheat::Clear,
            Cheat::Heal(Some(3)),
            Cheat::Spawnpoint,
            Cheat::SetHome,
            Cheat::Home,
            Cheat::Spawn,
            Cheat::Cheats(None),
            Cheat::Seed,
            Cheat::Diet,
            Cheat::KeepInventory(None),
            Cheat::KeepInventory(Some(true)),
            Cheat::Hunger,
            Cheat::Vehicle("boat"),
            Cheat::Ring(RingCmd::Build),
            Cheat::Ring(RingCmd::Clear),
        ];
        for c in all {
            assert_eq!(read(&c.line()), Some(Some(c)), "{}", c.line());
        }
    }

    #[test]
    fn bad_arguments_and_unknown_names_are_told_apart() {
        assert_eq!(read("/speed 11"), Some(None));
        assert_eq!(read("/speed nan"), Some(None));
        assert_eq!(read("/tntspeed 0"), Some(None));
        assert_eq!(read("/diet strict"), Some(None));
        assert_eq!(read("/give stone"), None);
    }

    #[test]
    fn difficulty_and_locate_parse_expected_words() {
        assert_eq!(Difficulty::parse_args(&[]), Some(None));
        assert_eq!(
            Difficulty::parse_args(&["peaceful"]),
            Some(Some(Difficulty::Peaceful))
        );
        assert_eq!(
            Difficulty::parse_args(&["Easy"]),
            Some(Some(Difficulty::Easy))
        );
        assert_eq!(
            Difficulty::parse_args(&["NORMAL"]),
            Some(Some(Difficulty::Normal))
        );
        assert_eq!(
            Difficulty::parse_args(&["hard"]),
            Some(Some(Difficulty::Hard))
        );
        assert_eq!(Difficulty::parse_args(&["brutal"]), None);
        assert_eq!(Difficulty::parse_args(&["easy", "hard"]), None);
        assert_eq!(Difficulty::default().word(), "normal");

        assert_eq!(
            LocateTarget::parse_args(&["sanctum"]),
            Some(LocateTarget::Sanctum)
        );
        assert_eq!(
            LocateTarget::parse_args(&["VILLAGE"]),
            Some(LocateTarget::Village)
        );
        assert_eq!(LocateTarget::parse_args(&[]), None);
        assert_eq!(LocateTarget::parse_args(&["unknown"]), None);
        assert_eq!(LocateTarget::parse_args(&["sanctum", "extra"]), None);
    }
}
