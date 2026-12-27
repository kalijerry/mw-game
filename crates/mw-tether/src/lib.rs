//! 轨道升降机的规则：缆绳分段试验和下放、爬升器班次、沿线供能。
//!
//! 只认段号、公斤和游戏时间，不读世界，不认识方块、物品、存档和画面。
//! 段号 0 贴着地面锚点，越往上越大。宿主把试过的缆段从轨道一段段放下来
//! （[`Cable::lower`]），接到锚点后按 [`Line::dispatch`] 发车、[`Line::settle`] 收车。
//!
//! - 缆的承重等于最弱一段。
//! - 两车的行程只能在会车站交错。
//! - 到达时刻在发车时算定，任意分步推进结果一致；每批货只在一辆车上，到站交付一次。
#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod cable;
mod line;
mod trip;

pub use cable::{Anchor, Cable, CableError, Segment, PROOF_PERMILLE, STRAND_KG};
pub use line::{Arrival, Line, Refusal, Supply, CORE_KG};
pub use trip::{Climber, Direction, Trip};
