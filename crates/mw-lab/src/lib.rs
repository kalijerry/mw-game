//! 实验功能的清单、开关状态和出错退回。
//!
//! 本包不依赖任何实验，也不依赖任何其他项目包。装配入口把实验清单交给 [`Session`]，
//! 实验代码只问自己是否启用。机制见 `docs/design/foundation/tech-lab.md`。
#![warn(missing_docs)]

mod session;

pub use session::{Experiment, Session};

/// 已登记的实验。新实验在这里加一行，实现放在自己的包里。
pub const EXPERIMENTS: &[Experiment] = &[
    Experiment {
        id: "occlusion-culling",
        title: "遮挡剔除",
        summary: "显卡判断区块是否被挡住，挡住的不画。需要支持间接多绘的显卡。",
    },
    Experiment {
        id: "far-horizon",
        title: "超远视距",
        summary: "能看到两公里外的地形轮廓。远处的树是估出来的轮廓，不显示建筑。",
    },
    Experiment {
        id: "upscale-general",
        title: "通用超分测试",
        summary: "按 50% 比例绘制并显示超分耗时。按 F3+Y 开关测试，关闭后恢复原画质设置。",
    },
    Experiment {
        id: "deep-continuation-terrain",
        title: "深层兼容续生成地形",
        summary: "在导入世界已保存边界外使用实验性深层兼容地形预设（高度 -64 至 319、海平面 62），不影响默认世界。",
    },
];
