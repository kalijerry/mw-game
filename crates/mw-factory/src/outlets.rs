//! Dispatch control is independent of the physical route. In-flight work
//! only depends on the pipe, even after its source stops pushing new batches.
use super::{Factory, BATCH, GEAR};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outlet {
    Press,
    Assembly,
}

impl Outlet {
    pub fn duration_ms(self) -> u64 {
        match self {
            Self::Press => GEAR.press_batch_ms,
            Self::Assembly => GEAR.assembly_batch_ms,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Manual {
    pub press: bool,
    pub assembly: bool,
}

impl Manual {
    pub fn none(&self) -> bool {
        !self.press && !self.assembly
    }

    // Retain the original checkpoint shape on fully automatic lines.
    pub fn version(&self) -> u32 {
        if self.none() {
            1
        } else {
            2
        }
    }
}

impl Factory {
    pub fn automatic(&self, outlet: Outlet) -> bool {
        match outlet {
            Outlet::Press => !self.0.manual.press,
            Outlet::Assembly => !self.0.manual.assembly,
        }
    }

    pub fn set_automatic(&mut self, outlet: Outlet, enabled: bool) {
        let state = &mut self.0;
        match outlet {
            Outlet::Press => state.manual.press = !enabled,
            Outlet::Assembly => state.manual.assembly = !enabled,
        }
        state.version = state.manual.version();
        state.settle(BATCH, true);
        debug_assert!(state.valid());
    }

    // A single settlement can move at most one completed batch per outlet.
    // Reuse the same capacity and connection checks without advancing time.
    pub fn eject_once(&mut self, outlet: Outlet) -> Result<(), String> {
        let held = |line: &Self| {
            let work = match outlet {
                Outlet::Press => line.0.press,
                Outlet::Assembly => line.0.assembly,
            };
            work.is_some_and(|w| w.progress == outlet.duration_ms())
        };
        if self.automatic(outlet) || !held(self) {
            return Err("没有待手动输出的批次".into());
        }
        let mut next = self.clone();
        next.set_automatic(outlet, true);
        if held(&next) {
            return Err("无法输出，请检查连接、缓冲区和仓库容量".into());
        }
        next.set_automatic(outlet, false);
        *self = next;
        Ok(())
    }
}
