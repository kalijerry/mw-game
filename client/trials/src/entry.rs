//! 进场要由服务端做的事写成指令：单人世界经本地服务器打开时，物品、模式、位置、时间和天气
//! 都归服务端管，界面这边改了不算。朝向、视距这些只影响画面的仍由界面自己装。

use crate::{Scene, Trial};

/// 站立眼高，景观机位给的是眼睛的位置。
const EYE: f32 = 1.62;

impl Trial {
    /// 服务端布景的场景进场时脚的位置。
    pub(crate) fn feet(&self) -> Option<[f32; 3]> {
        match self.scene {
            Scene::Hosted(hosted) => Some(hosted.feet),
            Scene::Hall(id, spot) => {
                let at = crate::hosted::hall(id).ok()?.origin.offset(spot);
                Some([at.x as f32 + 0.5, at.y as f32 + 0.05, at.z as f32 + 0.5])
            }
            Scene::Vista(_) => None,
        }
    }

    /// 进场后按顺序发给服务端的指令。要求房主开着作弊。
    pub fn commands(&self) -> Vec<String> {
        self.commands_at([0, 0], true)
    }

    /// 同 [`Self::commands`]，场景挪到了 `offset`（大地图里的一区）；`give` 为假时不再发物品。
    pub(crate) fn commands_at(&self, offset: [i32; 2], give: bool) -> Vec<String> {
        let mode = if self.creative {
            "creative"
        } else {
            "survival"
        };
        let mut out = vec![format!("/gamemode {mode}")];
        if self.creative || self.flying {
            out.push("/fly on".into());
        }
        let items = self.items.iter().filter(|_| give);
        out.extend(items.map(|(item, count)| format!("/give {item} {count}")));
        if let Some([x, y, z]) = self.feet() {
            let [x, z] = [x + offset[0] as f32, z + offset[1] as f32];
            out.push(format!("/tp {x} {y} {z}"));
            out.push("/time set 10".into());
        }
        if let Some(view) = self.view() {
            let [x, y, z] = view.eye;
            out.push(format!("/tp {x} {} {z}", y - EYE));
            out.push(format!("/time set {}", view.hours));
            out.push("/time freeze on".into());
            out.push(format!("/weather {}", view.weather));
        }
        // 这两个场景要试吃东西，进场先饿一截。
        if matches!(self.id, "crops" | "kitchen") {
            out.push("/hunger".into());
        }
        out
    }
}
