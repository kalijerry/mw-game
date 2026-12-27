//! 地面集输设备的登记：宿主按方块增删告诉账本，随储量一起存档，读档后不靠区块重新认。

use crate::{Station, WellSite, Wells};
use mw_runtime::{Reader, Writer};
use mw_world::BlockPos;

const KINDS: [Station; 3] = [Station::Gathering, Station::Pump, Station::Injection];

impl Wells {
    /// `pos` 处现在是哪种集输设备；`None` 表示那里没有（拆掉或换成了别的方块）。
    pub fn set_station(&mut self, pos: BlockPos, station: Option<Station>) {
        match station {
            Some(kind) => self.stations.insert(pos, kind),
            None => self.stations.remove(&pos),
        };
    }

    /// 全部设备的水平位置和种类。
    pub fn layout(&self) -> Vec<((i64, i64), Station)> {
        let spots = self.stations.iter();
        spots.map(|(p, &kind)| ((p.x, p.z), kind)).collect()
    }

    pub(crate) fn write_stations(&self, w: &mut Writer) {
        w.u32(self.stations.len() as u32);
        for (p, kind) in &self.stations {
            w.pos(*p).u8(*kind as u8);
        }
    }

    pub(crate) fn read_stations(&mut self, r: &mut Reader<'_>) -> Result<(), String> {
        for _ in 0..r.u32()? {
            let pos = r.pos()?;
            let kind = *KINDS.get(usize::from(r.u8()?)).ok_or("集输设备种类无效")?;
            if self.stations.insert(pos, kind).is_some() {
                return Err("集输设备位置重复".into());
            }
        }
        Ok(())
    }
}

impl WellSite {
    /// 宿主在方块变化时登记或撤销集输设备。
    pub fn set_station(&self, pos: BlockPos, station: Option<Station>) {
        let mut wells = self.0.write().unwrap_or_else(|e| e.into_inner());
        wells.set_station(pos, station);
    }

    /// 全部设备的水平位置和种类。
    pub fn layout(&self) -> Vec<((i64, i64), Station)> {
        let wells = self.0.read().unwrap_or_else(|e| e.into_inner());
        wells.layout()
    }

    /// `pos` 处登记的设备。
    pub fn station_at(&self, pos: BlockPos) -> Option<Station> {
        let wells = self.0.read().unwrap_or_else(|e| e.into_inner());
        wells.stations.get(&pos).copied()
    }

    /// 全部钻过进尺的井的水平位置。
    pub fn wells(&self) -> Vec<(i64, i64)> {
        let wells = self.0.read().unwrap_or_else(|e| e.into_inner());
        wells.bores.keys().map(|p| (p.x, p.z)).collect()
    }
}
