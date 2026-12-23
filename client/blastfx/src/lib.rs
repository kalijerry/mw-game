//! 爆炸的画面（样片原型）：一块固定大小的烟火场推演火、烟、尘，按小方块画进最高档的几何贴图。
//! 场的格数不随炸药个数变，几万个一起炸和一个的开销相同。
pub mod field;
mod light;
pub mod effect;
pub use effect::{Burst, BlastFx, Fuse, Shared, Spark, ID};
pub use field::{Field, Tuning, SIZE};
