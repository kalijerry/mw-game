//! 光束信号：探测器看着光束里有没有电流过来点灯；拉杆让转台换一边供电。

use crate::hosted::{at, settle};
use anyhow::Result;
use mw_network::authority::Scene;

/// 光路所在的行。
const Z: i32 = -8;

pub(crate) fn build(scene: &mut Scene<'_>) -> Result<()> {
    scene.put(at(-6, 1, Z), "chaff_burner")?;
    scene.put(at(-6, 1, Z + 1), "chest")?;
    scene.fill(at(-6, 1, Z + 1), 0, "straw", 64)?;
    scene.put(at(-5, 1, Z), "beam_relay")?;
    scene.put(at(-2, 1, Z), "beam_detector")?;
    scene.put(at(-2, 1, Z + 1), "signal_wire")?;
    scene.put(at(-2, 1, Z + 2), "signal_lamp")?;
    // 转台放下时朝东，拉一下拉杆转向南。
    scene.put(at(2, 1, Z), "beam_turntable")?;
    scene.put(at(2, 1, Z - 1), "lever")?;
    scene.put(at(5, 1, Z), "beam_relay")?;
    scene.put(at(6, 1, Z), "cable")?;
    scene.put(at(7, 1, Z), "essence_furnace")?;
    scene.put(at(2, 1, Z + 4), "beam_relay")?;
    scene.feed(at(7, 1, Z), "log", 32)?;
    settle(scene, 60)?;
    Ok(())
}
