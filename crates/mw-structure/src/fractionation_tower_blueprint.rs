//! 分馏塔的底座、逐层编号出口、塔壁和顶盖蓝图。

use mw_world::{BlockRegistry, Coord};

/// 一档既有分馏塔控制器及对应的工艺结构。
#[derive(Clone, Copy)]
pub struct Tower {
    /// 蓝图的稳定编号。
    pub id: &'static str,
    /// 可放置的控制器方块名。
    pub controller: &'static str,
    /// 塔节数量。
    pub layers: u8,
}

/// 电气时代的四种层数使用现有分馏塔控制器。
pub const TOWERS: [Tower; 4] = [
    Tower {
        id: "base:fractionation_tower_2",
        controller: "base:tower_controller_t2",
        layers: 2,
    },
    Tower {
        id: "base:fractionation_tower_3",
        controller: "base:tower_controller_t3",
        layers: 3,
    },
    Tower {
        id: "base:fractionation_tower_4",
        controller: "base:tower_controller_t4",
        layers: 4,
    },
    Tower {
        id: "base:fractionation_tower_5",
        controller: "base:tower_controller_t5",
        layers: 5,
    },
];

impl Tower {
    fn wall(self) -> String {
        format!("base:shell_t{}", self.layers)
    }

    fn port(self, kind: &str) -> String {
        format!("base:port_{kind}_t{}", self.layers)
    }

    /// 生成蓝图，精简方块表缺少必需部件时跳过。
    pub fn blueprint(self, blocks: &dyn BlockRegistry) -> Option<String> {
        let wall = self.wall();
        let input = self.port("fluid_in");
        let output = self.port("fluid_out");
        let power = self.port("energy");
        if [self.controller, &wall, &input, &output, &power]
            .into_iter()
            .any(|name| blocks.lookup(name).is_none())
        {
            return None;
        }

        let num = self.layers;
        let mut cells = vec![
            port([1, 0, 0], &input, "fluid_in", 0),
            port([0, 0, 1], &power, "power", 0),
        ];
        if num < 5 {
            cells.push(port([-1, 0, 0], &output, "fluid_out", num));
        }
        for index in 0..num {
            cells.push(port(
                [-1, Coord::from(index) + 1, 0],
                &output,
                "fluid_out",
                index,
            ));
        }

        let walls = [
            [-1, 1, 1],
            [0, 1, 1],
            [1, 1, 1],
            [1, 1, 0],
            [1, 1, -1],
            [0, 1, -1],
            [-1, 1, -1],
        ];
        let segment = walls.map(|[x, y, z]| {
            let window = if x == 1 && z == 0 {
                r#","?base:shell_window""#
            } else {
                ""
            };
            format!(r#"{{"at":[{x},{y},{z}],"blocks":["{wall}"{window}]}}"#)
        });
        let id = self.id;
        let controller = self.controller;
        Some(format!(
            r#"{{"id":"{id}","controllers":["{controller}"],"cells":[{}],
"telescope":{{"step":[0,1,0],"min":{num},"max":{num},"cells":[{}],
"tail":[{{"at":[0,1,0],"blocks":["{wall}"]}}]}}}}"#,
            cells.join(","),
            segment.join(","),
        ))
    }
}

fn port([x, y, z]: [Coord; 3], block: &str, kind: &str, index: u8) -> String {
    format!(r#"{{"at":[{x},{y},{z}],"blocks":["{block}"],"port":"{kind}","index":{index}}}"#)
}
