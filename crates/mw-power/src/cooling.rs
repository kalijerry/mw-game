//! 变流柜的散热：纯整数。柜带的设备越多发热越大，散不掉就少省电，不损坏、不停机。
//!
//! 一台柜自己散得掉带两台设备的热。风冷便宜、每台多带一台，占柜的一个面；
//! 水冷每台多带四台，但要贴着水管接循环水。

/// 贴在变流柜上的散热器。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cooler {
    /// 风冷。
    Air,
    /// 水冷。
    Water,
}

/// 柜子自己能带几台设备。
const BARE: usize = 2;
const AIR: usize = 1;
const WATER: usize = 4;

/// 带着这些散热器的柜能带几台设备不降效。每项第二个值是它有没有贴着水管。
pub fn heat_capacity(coolers: impl IntoIterator<Item = (Cooler, bool)>) -> usize {
    BARE + coolers
        .into_iter()
        .map(|(c, piped)| match c {
            Cooler::Air => AIR,
            Cooler::Water if piped => WATER,
            Cooler::Water => 0,
        })
        .sum::<usize>()
}

/// 省电打过散热折扣后的耗电千分比。`permille` 是散热足够时的耗电，`load` 是柜带的设备数。
pub fn cooled(permille: u32, load: usize, capacity: usize) -> u32 {
    if load <= capacity {
        return permille;
    }
    let saving = u64::from(1000u32.saturating_sub(permille)) * capacity as u64 / load as u64;
    1000 - saving as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crowding_a_cabinet_shrinks_its_saving_until_coolers_are_added() {
        assert_eq!(cooled(800, 2, heat_capacity([])), 800);
        assert_eq!(cooled(800, 4, heat_capacity([])), 900);
        let air = [(Cooler::Air, false); 2];
        assert_eq!(cooled(800, 4, heat_capacity(air)), 800);
        assert_eq!(cooled(800, 4, heat_capacity([(Cooler::Water, true)])), 800);
    }

    #[test]
    fn a_dry_water_cooler_does_nothing() {
        assert_eq!(heat_capacity([(Cooler::Water, false)]), 2);
    }
}
