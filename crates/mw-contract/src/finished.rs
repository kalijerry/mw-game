//! 办完的区域项目：工地在哪、当时各分项按哪种做法。建成后的用途由别的规则包读它。

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{Board, Pos};

/// 一项建成的区域项目。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Finished {
    /// 经办的办事处封最后一批箱时的位置。
    pub office: Pos,
    /// 收箱的工地台。
    pub site: Pos,
    /// 有两种以上做法的分项最后选了哪种。
    pub specs: BTreeMap<String, String>,
}

impl Board {
    /// 全部建成的区域项目，按名字排序。
    pub fn finished(&self) -> impl Iterator<Item = (&str, &Finished)> {
        self.finished.iter().map(|(id, f)| (id.as_str(), f))
    }

    /// `at` 处的台子这一刻有没有电；不是办事处或工地台为否。
    pub fn powered(&self, at: Pos) -> bool {
        let site = self.sites.iter().find(|s| s.0 == at).map(|s| s.1.powered);
        site.or_else(|| self.office(at).map(|o| o.powered))
            .unwrap_or(false)
    }
}
