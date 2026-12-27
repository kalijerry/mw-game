//! 用途清单，从数据文件读。

use std::collections::BTreeMap;

use mw_contract::Stock;
use serde::Deserialize;

/// 一项工程建成后的用途。
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Service {
    /// 合同清单里的项目名。
    pub project: String,
    /// 多久结一次（游戏时间，毫秒）。
    pub every_ms: u64,
    /// 按哪个分项当初的做法决定产出。
    #[serde(default)]
    pub lot: Option<String>,
    /// 做法名到一批产出；不分做法时用空字符串。
    #[serde(default)]
    pub give: BTreeMap<String, Stock>,
    /// 一次从工地台运回办事处多少件。
    #[serde(default)]
    pub freight: u64,
    /// 能不能乘它往返两端。
    #[serde(default)]
    pub ride: bool,
}

/// 清单写错的地方。
#[derive(Debug, PartialEq, Eq)]
pub struct ServiceError(pub String);

impl std::fmt::Display for ServiceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "工程用途清单有误：{}", self.0)
    }
}

impl std::error::Error for ServiceError {}

/// 全部用途。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Services(Vec<Service>);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    services: Vec<Service>,
}

impl Services {
    /// 读一份 `{"services":[…]}`。
    pub fn parse(text: &str) -> Result<Self, ServiceError> {
        let file: File = serde_json::from_str(text).map_err(|e| ServiceError(e.to_string()))?;
        for (i, s) in file.services.iter().enumerate() {
            let twice = file.services[..i].iter().any(|o| o.project == s.project);
            let idle = s.give.is_empty() && s.freight == 0 && !s.ride;
            if twice || idle || s.every_ms == 0 {
                return Err(ServiceError(format!(
                    "{} 重复、没有用途或周期是 0",
                    s.project
                )));
            }
        }
        Ok(Self(file.services))
    }

    /// 全部用途。
    pub fn all(&self) -> &[Service] {
        &self.0
    }

    /// 按项目名找。
    pub fn get(&self, project: &str) -> Option<&Service> {
        self.0.iter().find(|s| s.project == project)
    }
}
