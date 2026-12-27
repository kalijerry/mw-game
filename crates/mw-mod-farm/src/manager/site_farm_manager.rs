//! 从 `manager` 拆出：`site_farm_manager`、`module_farm_manager_module`。

use super::*;

impl Site for FarmManager {
    const ID: &'static str = FARM_MANAGER_ID;
    type View = FarmManagerView;
    fn place(_: &[&str]) -> Result<Self, String> {
        let mut m = Self {
            zones: Vec::new(),
            cells: Vec::new(),
            fertilizer: 0,
            water_micro: 0,
            outputs: BTreeMap::new(),
            now: 0,
            probe: 0,
            out: Outbox::default(),
        };
        m.look();
        Ok(m)
    }
    fn edit(&mut self, op: &str, args: &[&str]) -> Result<Vec<u8>, String> {
        match op {
            "world" => {
                let (_, names) = self.out.take_read(args)?;
                if !names.iter().any(|n| n == "?") {
                    self.cells.resize(interior(&names), Cell::Empty);
                }
            }
            "module" => self.module(args)?,
            "store" => {
                let [item, n] = args else {
                    return Err("应给出物品名与数量".into());
                };
                self.install(item, n)?;
            }
            "zone" => self.choose(args)?,
            "supply" => {
                let [f, w] = args else {
                    return Err("应给出肥料份数与水量".into());
                };
                let f = self.fertilizer.checked_add(parse(f)?).ok_or("肥料过多")?;
                let w = self.water_micro.checked_add(parse(w)?).ok_or("水量过多")?;
                (self.fertilizer, self.water_micro) = (f, w);
            }
            "take" => self.take(args)?,
            "unload" => {
                let [item, n] = args else {
                    return Err("应给出物品名与数量".into());
                };
                self.take(&[&format!("base:{item}"), n])?;
            }
            _ => return Err("农场管理器没有这个操作".into()),
        }
        self.settle(self.now);
        Ok(Vec::new())
    }
    fn delay_ms(&self, _: u64) -> Option<NonZeroU64> {
        let work = self.next_due().map(|due| due - self.now);
        let look = PROBE_MS - self.probe;
        NonZeroU64::new(work.map_or(look, |w| w.min(look)))
    }
    fn advance(&mut self, from: u64, to: u64, _: u64) -> bool {
        let waited = self.probe + (to - from);
        if waited >= PROBE_MS {
            self.look();
        }
        self.probe = waited % PROBE_MS;
        self.settle(self.now + (to - from));
        true
    }
    fn view(&self) -> FarmManagerView {
        FarmManagerView {
            cells: self.cells.len(),
            planted: self.cells.iter().filter(|c| **c != Cell::Empty).count(),
            zones: self.zones.clone(),
            fertilizer: self.fertilizer,
            water_micro: self.water_micro,
            outputs: self.outputs.clone(),
            requests: self.out.pending().to_vec(),
        }
    }
    fn encode(&self) -> Vec<u8> {
        self.to_bytes()
    }
    fn decode(bytes: &[u8]) -> Result<Self, String> {
        Self::from_bytes(bytes)
    }
}

impl Module for FarmManagerModule {
    fn id(&self) -> &'static str {
        FARM_MANAGER_ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let reg = b.registry();
        reg.kind("block");
        reg.ids("block", [MANAGER_BLOCK.to_owned()])?;
        b.system(Sites::<FarmManager>::new(b.seed()))
    }
}
