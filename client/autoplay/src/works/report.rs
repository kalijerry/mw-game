//! 建厂跑法的结果：一项一行，写成和里程碑报告一样的 JSON，好用同一个脚本汇成明细表。

use super::steel::Steel;
use crate::bot::{Bot, Stuck};
use crate::diary::clock;

/// 一项跑下来的结果。
pub struct Outcome {
    era: &'static str,
    name: &'static str,
    game_secs: f64,
    deaths: u32,
    pulled: u64,
    /// 没做成的原因。
    pub stuck: Option<String>,
}

/// 会跑的几项：名字、时代、表里的叫法、已知做不成时的原因。
const WORKS: [(&str, &str, &str, &str); 18] = [
    (
        "steam_hammer",
        "蒸汽",
        "二档蒸汽机经变速箱带蒸汽锤砸锌矿与锻钢杆（作弊发机器和料）",
        "",
    ),
    (
        "power_station",
        "蒸汽",
        "蒸汽动力站工程到第一批电缆，全程蒸汽传动（作弊发货物和设备）",
        "",
    ),
    (
        "steel_hot_blast",
        "电气",
        "热风炼钢：焦炉煤气烧热风炉，热风进转炉（作弊发机器、电源和料）",
        "",
    ),
    (
        "steel_steam",
        "蒸汽",
        "蒸汽传动炼钢，氧气由一档电解机出（作弊发机器和料）",
        "",
    ),
    (
        "reactor_line",
        "电气",
        "取水机经管子给三节反应炉进水，洗重砂得锆英砂（作弊发机器、电源和料）",
        "",
    ),
    (
        "rubber_line",
        "电气",
        "热解聚乙烯膜得石脑油，硫化出橡胶板（作弊发机器、电源和料）",
        "",
    ),
    (
        "aluminum_line",
        "电气",
        "铝土矿到铝板，阳极块用二档装配机（作弊发机器、电源、发电机和原料）",
        "",
    ),
    (
        "steel_line",
        "电气",
        "高炉铁水和空分氧气进转炉，铸钢锭（作弊发机器、电源和料）",
        "",
    ),
    (
        "steam_line",
        "蒸汽",
        "蒸汽传动炼焦、熄焦、炼铁（作弊发机器和料）",
        "",
    ),
    (
        "tungsten_plate",
        "智能",
        "流体线出钨板（作弊发机器、电源和矿料）",
        "",
    ),
    (
        "two_fluids",
        "智能",
        "两路流体进一台铸造厂出五档机壳（作弊发机器、电源和料）",
        "",
    ),
    (
        "two_fluids_coal",
        "智能",
        "同上，烧煤供电经三档变压器（作弊发机器、发电机和料）",
        "",
    ),
    (
        "step_up_five",
        "智能",
        "三级变压器带动五档元件线（作弊发机器、发电机和料）",
        "",
    ),
    (
        "step_up",
        "智能",
        "两级变压器带动四档粉碎机（作弊发机器、发电机和料）",
        "",
    ),
    ("chip_shop", "信息", "芯片车间出裸片（作弊发料）", ""),
    (
        "light_omni",
        "轻量版",
        "七件核心和万象仪（直接用料实做）",
        "",
    ),
    (
        "particle_collector",
        "智能",
        "收集器出星际微粒（作弊发料）",
        "",
    ),
    (
        "catalyst_forge",
        "超越",
        "催化熔炉出星熔合金（作弊发料）",
        "",
    ),
];

impl Bot {
    /// 跑一项 `id`，记下用时和卡住的原因。建厂的料、机器和进料都是开作弊发的。
    pub fn run_work(&mut self, id: &str, seed: i64) -> Result<Outcome, Stuck> {
        let found = WORKS.iter().find(|w| w.0 == id);
        let &(_, era, name, known) = found.ok_or_else(|| format!("没有建厂跑法 {id}"))?;
        let done = match id {
            "catalyst_forge" => self.run_forge(seed),
            "light_omni" => self.run_light_omni(),
            "particle_collector" => self.run_collector(),
            "tungsten_plate" => self.run_tungsten(),
            "two_fluids" => self.run_two_fluids(false),
            "two_fluids_coal" => self.run_two_fluids(true),
            "step_up" => self.run_step_up(),
            "step_up_five" => self.run_step_up_five(),
            "steam_line" => self.run_steam(),
            "steam_hammer" => self.run_steam_hammer(),
            "power_station" => self.run_power_station(),
            "steel_line" => self.run_steel(Steel::Oxygen),
            "steel_hot_blast" => self.run_steel(Steel::HotBlast),
            "steel_steam" => self.run_steel(Steel::Steam),
            "rubber_line" => self.run_rubber(),
            "reactor_line" => self.run_reactor(),
            "aluminum_line" => self.run_aluminum(),
            _ => self.raise_hall(id, seed).and_then(|h| self.run_hall(&h)),
        };
        let total = &self.diary.all;
        match &done {
            Ok(n) => eprintln!("{id}：拿到 {n} 件，游戏 {}", clock(total.total())),
            Err(why) => eprintln!("{id} 没做成：{why}"),
        }
        let stuck = done.err().map(|why| {
            // 报错后面跟着各个口的现状，表里只留第一句。
            let first = why.split('。').next().unwrap_or_default();
            // 已知原因只说明“出不了货”，别的地方卡住不能算在它头上。
            match known {
                "" => first.to_owned(),
                known if first.contains("只出") => format!("{first}（{known}）"),
                _ => first.to_owned(),
            }
        });
        Ok(Outcome {
            era,
            name,
            game_secs: total.total(),
            deaths: total.deaths,
            pulled: total.pulled,
            stuck,
        })
    }
}

/// 写成单种子报告的 JSON。
pub fn to_json(seed: i64, outcomes: &[Outcome]) -> String {
    let stages: Vec<String> = outcomes
        .iter()
        .map(|o| {
            format!(
                r#"{{"era":{:?},"name":{:?},"done":{},"game_secs":{:.1},"deaths":{},"pulled":{},"stuck":{:?},"stuck_pos":null}}"#,
                o.era,
                o.name,
                o.stuck.is_none(),
                o.game_secs,
                o.deaths,
                o.pulled,
                o.stuck.as_deref().unwrap_or(""),
            )
        })
        .collect();
    let stages = stages.join(",");
    format!(r#"{{"seed":{seed},"attempts":[{{"stages":[{stages}]}}]}}"#)
}
