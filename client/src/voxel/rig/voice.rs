//! 一台机器干活时是哪一类动静，给声音用：造型里写了 `voice` 就听它的，没写按怎么动推出来。

use super::{motion::Op, Look, Rig};
use serde::Deserialize;

/// 上下行程不到这么多造型单位的不算锻打。
const HEAVY: f32 = 3.;

/// 干活时的动静。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Voice {
    /// 一下一下地砸：有上下行程大的部件。
    Press,
    /// 转：有轮子、轴、辊。
    Turn,
    /// 来回晃、推拉。
    Shake,
    /// 没有会动的大件，只有低低的嗡声。
    Hum,
}

impl Rig {
    /// 干活时发哪一类声音。
    pub fn voice(&self) -> Voice {
        if let Some(voice) = self.voice {
            return voice;
        }
        let working = self.groups.iter().filter(|g| {
            let shown = g.when.is_empty() || g.when.contains(&Look::Run);
            // 带缩放的组是烟团、火星，它们往上飘不算机器在动。
            let puff = g.ops.iter().any(|op| matches!(op, Op::Swell { .. }));
            !g.always && shown && !puff
        });
        let (mut turns, mut shakes) = (false, false);
        for op in working.flat_map(|g| &g.ops) {
            match op {
                Op::Spin { .. } => turns = true,
                Op::Swing { .. } => shakes = true,
                Op::Slide { dir, curve } => {
                    let values = curve.keys.iter().map(|k| k[1]);
                    let (low, high) = values.fold((0f32, 0f32), |(a, b), v| (a.min(v), b.max(v)));
                    if dir[1].abs() * (high - low) >= HEAVY {
                        return Voice::Press;
                    }
                    shakes = true;
                }
                Op::Swell { .. } => {}
            }
        }
        match (turns, shakes) {
            (true, _) => Voice::Turn,
            (false, true) => Voice::Shake,
            (false, false) => Voice::Hum,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voxel::rig::parse;

    fn voice(ops: &str, extra: &str) -> Voice {
        let text = format!(
            r#"{{"m":{{"size":[1,1,1],{extra}"groups":[{{"ops":[{ops}],"solids":[]}}]}}}}"#
        );
        parse(&text).unwrap()["m"].voice()
    }

    #[test]
    fn motion_decides_unless_the_rig_says_otherwise() {
        let spin = r#"{"spin":{"axis":"x","pivot":[0,0,0],"period":1}}"#;
        let drop =
            r#"{"slide":{"dir":[0,1,0],"curve":{"period":1,"keys":[[0,0],[0.5,-6],[1,0]]}}}"#;
        let push = r#"{"slide":{"dir":[1,0,0],"curve":{"period":1,"keys":[[0,0],[0.5,6],[1,0]]}}}"#;
        assert_eq!(voice(spin, ""), Voice::Turn);
        assert_eq!(voice(&format!("{spin},{drop}"), ""), Voice::Press);
        assert_eq!(voice(push, ""), Voice::Shake);
        assert_eq!(voice("", ""), Voice::Hum);
        let puff = r#"{"swell":{"pivot":[0,0,0],"curve":{"period":1,"keys":[[0,1],[1,1]]}}}"#;
        assert_eq!(voice(&format!("{drop},{puff}"), ""), Voice::Hum);
        assert_eq!(voice(spin, r#""voice":"hum","#), Voice::Hum);
    }
}
