//! 工艺结构的停工原因文字：装配线的等待原因，以及散架、缺耗材一类结构停工。

use mw_factory_host::{
    MachineWindow, WindowState, ASSEMBLY_LENGTH, ASSEMBLY_MISSING, ASSEMBLY_OCCUPIED,
    ASSEMBLY_OUTPUT_SPACE,
};

/// 装配线的一条等待原因；别的原因码为 `None`。
pub(super) fn assembly_line(w: &MachineWindow, item: &dyn Fn(&str) -> String) -> Option<String> {
    let stage = w.reason_item.as_str();
    let line = match w.reason {
        ASSEMBLY_MISSING => {
            let missing = w.missing.first()?;
            let name = item(&missing.key);
            let short = missing.need.saturating_sub(missing.have).to_string();
            crate::i18n::tr_args(
                "play.assembly.wait.missing",
                &[("stage", stage), ("item", &name), ("short", &short)],
            )
        }
        ASSEMBLY_OCCUPIED => {
            crate::i18n::tr_args("play.assembly.wait.occupied", &[("stage", stage)])
        }
        ASSEMBLY_OUTPUT_SPACE => crate::i18n::tr("play.assembly.wait.output_space"),
        ASSEMBLY_LENGTH => crate::i18n::tr_args("play.assembly.wait.length", &[("need", stage)]),
        _ => return None,
    };
    Some(line)
}

/// 结构停工原因的词条键；没有停工为 `None`。
pub(super) fn stall_key(stall: u8) -> Option<&'static str> {
    Some(match stall {
        0 => return None,
        1 => "play.process.stall.unformed",
        2 => "play.process.stall.missing_supply",
        3 => "play.process.stall.no_power_port",
        4 => "play.process.stall.missing_survey",
        5 => "play.process.stall.reactor_coil",
        6 => "play.process.stall.reactor_heating",
        7 => "play.process.stall.reactor_catalyst",
        // 分馏塔的出口满掩码，具体哪一口在读数行里。
        _ => "play.process.stall.outlet_full",
    })
}

/// 状态行里替代“没有配方”的结构原因。
pub(super) fn idle_reason(w: &MachineWindow) -> Option<String> {
    let p = w.process.as_ref()?;
    if w.state != WindowState::Idle {
        return None;
    }
    if w.reason == ASSEMBLY_LENGTH {
        return assembly_line(w, &|key| key.to_owned());
    }
    (w.reason == 0)
        .then_some(())
        .and_then(|()| stall_key(p.stall))
        .map(crate::i18n::tr)
}
