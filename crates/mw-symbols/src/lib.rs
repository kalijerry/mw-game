//! 用归档的符号文件把地址还原成函数、源码文件和行号（含内联展开）。
//!
//! 公开接口：[`Symbols`] 打开一份符号文件并查地址，[`SymbolDir`] 在解压出来的符号目录里
//! 按模块名和构建编号挑文件，[`symbolize`] 处理整份崩溃报告，
//! [`Hotspots`] 把采样结果归总成热点表和反汇编。
//! 结果写成给人和 AI 读的 `mw-diag/1` 文本。
//! 支持 PDB、带 DWARF 的 ELF 和 macOS 的 `.dSYM`。编号对不上时报错，不给出错位的结果。
#![warn(missing_docs)]

mod asm;
mod crash_asm;
mod dir;
mod file;
mod flame;
mod hot;
mod source;
mod stack;
mod text;

pub use crash_asm::disassemble_crash_frame;
pub use dir::SymbolDir;
pub use file::{Error, Location, Symbols};
pub use flame::Flame;
pub use hot::Hotspots;
pub use mw_stack::Profile;
pub use source::excerpt;
pub use stack::{symbolize, Header, Stack, StackFrame};
