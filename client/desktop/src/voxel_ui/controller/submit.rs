//! 在排入任何操作前核对完整程序、设备名和名额。
use super::{tr, tr_args, Names, Panel, Program, NAME, PROGRAM};
use mw_program::to_luau;

// 与控制器规则 MAX_LABELLED 对齐，桌面入口不直接依赖控制器运行时。
const MAX_LABELLED: usize = 128;

impl Panel {
    pub(super) fn name_error(&self) -> Option<String> {
        let mut used = 0;
        for d in &self.devices {
            let label = d.draft();
            if label.chars().nth(mw_program::MAX_LABEL).is_some() {
                return Some(tr_args(
                    "ui.controller.name_limit",
                    &[("max", &mw_program::MAX_LABEL.to_string())],
                ));
            }
            used += usize::from(!label.is_empty());
        }
        (used > MAX_LABELLED).then(|| {
            tr_args(
                "ui.controller.device_limit",
                &[("max", &MAX_LABELLED.to_string())],
            )
        })
    }

    pub(super) fn setting(program: &Program) -> Result<String, String> {
        let setting = format!("{PROGRAM}{}", to_luau(program));
        mw_net::AuthorityCommand::check_factory_setting(&setting).map_err(|e| e.to_string())?;
        Ok(setting)
    }

    pub(super) fn edited(&mut self, names: &dyn Names) {
        self.message = None;
        self.setting_error = self.parse(names).ok().and_then(|p| Self::setting(&p).err());
    }

    /// 改过的名字和整份程序排进发送队列。
    pub(in crate::voxel_ui) fn save(&mut self, names: &dyn Names) {
        let program = match self.parse(names) {
            Ok(program) => program,
            Err(e) => {
                self.message = Some(e.to_string());
                return;
            }
        };
        let setting = match Self::setting(&program) {
            Ok(setting) => setting,
            Err(e) => {
                self.setting_error = Some(e);
                return;
            }
        };
        self.setting_error = None;
        if let Some(error) = self.name_error() {
            self.message = Some(error);
            return;
        }
        let mut changes = Vec::new();
        for d in &mut self.devices {
            let label = d.draft();
            if label == d.saved && !d.queued {
                continue;
            }
            let spec = format!("{NAME}{},{},{}:{label}", d.at.x, d.at.y, d.at.z);
            if let Err(e) = mw_net::AuthorityCommand::check_factory_setting(&spec) {
                self.message = Some(e.to_string());
                return;
            }
            let assigning = !label.is_empty();
            changes.push((assigning, &mut d.queued, spec));
        }
        // 先腾出名额。只记录发过请求，保留读回的名字供重试或改回。
        changes.sort_by_key(|c| c.0);
        for (_, queued, spec) in changes {
            *queued = true;
            self.out.push(spec);
        }
        self.out.push(setting);
        let missing: Vec<_> = program
            .labels()
            .into_iter()
            .filter(|l| !self.devices.iter().any(|d| d.draft() == *l))
            .collect();
        self.message = Some(if missing.is_empty() {
            tr("ui.controller.queued")
        } else {
            tr_args(
                "ui.controller.queued_missing",
                &[("names", &missing.join("、"))],
            )
        });
    }
}
