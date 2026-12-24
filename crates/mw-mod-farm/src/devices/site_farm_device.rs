//! 从 `devices` 拆出：`site_farm_device`、`module_farm_devices_module`。

use super::*;

impl Site for FarmDevice {
    const ID: &'static str = FARM_DEVICES_ID;
    type View = FarmDeviceView;
    fn place(args: &[&str]) -> Result<Self, String> {
        let [name] = args else {
            return Err("放置参数应为机器种类".into());
        };
        let kind = Kind::ALL
            .into_iter()
            .find(|k| k.name() == *name)
            .ok_or("未知农区机器")?;
        let mut d = Self {
            kind,
            placed_well: kind.offsets().is_empty(),
            supply: 0,
            pending: 0,
            progress: 0,
            probe: 0,
            raining: false,
            saplings: None,
            out: Outbox::default(),
        };
        d.look();
        Ok(d)
    }
    fn edit(&mut self, op: &str, args: &[&str]) -> Result<Vec<u8>, String> {
        match (op, self.kind) {
            ("world", _) => {
                let (_, names) = self.out.take_read(args)?;
                let suits = self.kind.suits(&names);
                // 有格子还没读到时保留上一次的结论。
                if suits || !names.iter().any(|n| n == "?") {
                    self.placed_well = suits;
                }
            }
            ("feed", Kind::Pond | Kind::LargePond) | ("water", Kind::Nursery) => {
                self.add_supply(args)?;
            }
            ("load", Kind::Nursery) => {
                let [a, b] = args else {
                    return Err("应给出两种树苗".into());
                };
                if !a.starts_with("base:sapling") || !b.starts_with("base:sapling") || a == b {
                    return Err("需要两种不同的树苗".into());
                }
                if self.saplings.is_some() {
                    return Err("苗圃里已有树苗".into());
                }
                self.saplings = Some(((*a).into(), (*b).into()));
            }
            ("rain", Kind::RainCatcher) => {
                self.raining = match args {
                    ["0"] => false,
                    ["1"] => true,
                    _ => return Err("下雨状态应为 0 或 1".into()),
                };
            }
            ("unload", _) => unload(self.kind.name(), &mut self.pending, args)?,
            ("take", _) => {
                if self.pending == 0 {
                    return Err("没有可取的产物".into());
                }
                return Ok(std::mem::take(&mut self.pending).to_string().into_bytes());
            }
            _ => return Err("这台机器没有这个操作".into()),
        }
        Ok(Vec::new())
    }
    fn delay_ms(&self, _: u64) -> Option<NonZeroU64> {
        let look = (!self.kind.offsets().is_empty()).then(|| PROBE_MS - self.probe);
        let work = self
            .runnable()
            .then(|| self.kind.period_ms() - self.progress);
        look.into_iter().chain(work).min().and_then(NonZeroU64::new)
    }
    fn advance(&mut self, from: u64, to: u64, _: u64) -> bool {
        let mut left = to - from;
        let mut changed = false;
        if !self.kind.offsets().is_empty() {
            let waited = self.probe + left;
            if waited >= PROBE_MS {
                self.look();
                changed = true;
            }
            self.probe = waited % PROBE_MS;
        }
        while left > 0 && self.runnable() {
            let step = left.min(self.kind.period_ms() - self.progress);
            left -= step;
            self.progress += step;
            if self.progress == self.kind.period_ms() {
                self.progress = 0;
                self.complete();
                changed = true;
            }
        }
        changed
    }
    fn view(&self) -> FarmDeviceView {
        FarmDeviceView {
            kind: self.kind.name(),
            placed_well: self.placed_well,
            supply: self.supply,
            pending: self.pending,
            progress_ms: self.progress,
            requests: self.out.pending().to_vec(),
            rain_seen: (self.kind == Kind::RainCatcher).then_some(self.raining),
        }
    }
    fn encode(&self) -> Vec<u8> {
        let mut bytes = Vec::new();
        self.out.encode_into(&mut bytes);
        let mut e = Enc::new();
        e.u8(self.kind as u8)
            .u8(self.placed_well.into())
            .u32(self.supply)
            .u32(self.pending)
            .u64(self.progress)
            .u64(self.probe);
        let (a, b) = self.saplings.clone().unwrap_or_default();
        e.str(&a).str(&b).u8(self.raining.into());
        bytes.extend(e.finish());
        bytes
    }
    fn decode(bytes: &[u8]) -> Result<Self, String> {
        let mut rest = bytes;
        let out = Outbox::decode_from(&mut rest)?;
        let mut d = Dec::new(rest);
        let kind = *Kind::ALL.get(usize::from(d.u8()?)).ok_or("未知农区机器")?;
        let placed_well = d.u8()? == 1;
        let (supply, pending) = (d.u32()?, d.u32()?);
        let (progress, probe) = (d.u64()?, d.u64()?);
        let (a, b) = (d.str()?.to_owned(), d.str()?.to_owned());
        let raining = d.u8()? == 1;
        d.finish()?;
        if progress >= kind.period_ms() || probe >= PROBE_MS {
            return Err("农区机器进度非法".into());
        }
        Ok(Self {
            kind,
            placed_well,
            supply,
            pending,
            progress,
            probe,
            raining,
            saplings: (!a.is_empty()).then_some((a, b)),
            out,
        })
    }
}

impl Module for FarmDevicesModule {
    fn id(&self) -> &'static str {
        FARM_DEVICES_ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let reg = b.registry();
        reg.kind("block");
        reg.ids("block", DEVICE_BLOCKS.map(|d| d.0.to_owned()))?;
        b.system(Sites::<FarmDevice>::new(b.seed()))
    }
}
