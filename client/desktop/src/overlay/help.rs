//! `/help`：不带参数列出可用指令，带指令名给用法和说明。单机和联机共用。

use super::Overlay;
use mw_chat::spec::{allowed_specs, find};
use mw_ui::i18n::tr_args;

impl Overlay {
    /// `allowed` 为假时不列出需要作弊权限的指令。
    pub(crate) fn help(&mut self, name: Option<&str>, allowed: bool) {
        let Some(name) = name else {
            let names: Vec<String> = allowed_specs(allowed)
                .map(|s| format!("/{}", s.name))
                .collect();
            let names = names.join(" ");
            return self.ok(tr_args("desk.exec.help_list", &[("names", &names)]));
        };
        match find(name).filter(|s| allowed || !s.privileged) {
            Some(s) => self.ok(format!("{}\n{}", s.usage_text(), s.help_text())),
            None => self.fail(tr_args("desk.exec.help_unknown", &[("name", name)])),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn help_shows_the_usage_of_a_command() {
        let mut o = Overlay::new(None);
        let mut said = |name| {
            o.chat.log.clear();
            o.help(name, true);
            let lines = o.chat.log.recent(100, 0);
            lines
                .iter()
                .map(|l| l.text.as_str())
                .collect::<Vec<_>>()
                .join("\n")
        };
        let usage = said(Some("tp"));
        assert!(usage.contains("/tp") && !usage.contains("/give"), "{usage}");
        let all = said(None);
        assert!(all.contains("/tp") && all.contains("/give"), "{all}");
    }
}
