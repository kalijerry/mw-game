//! 核电站样板的蒸汽回路：堆芯出汽、汽轮机用汽，冷凝水回到堆芯旁的水罐再进堆芯。
//!
//! 管道的路线在方块数据里，这里只管让每条管朝对的方向流（起点和下一格写在
//! `data/nuclear_plant_pipes.txt`，与方块数据由同一个脚本生成），以及堆芯旁水罐的位置与水量。

const DATA: &str = include_str!("../data/nuclear_plant_pipes.txt");
/// 水罐相对堆芯控制器的位置（堆芯朝北）。
pub(crate) const TANK: [i32; 3] = [0, 0, 8];
/// 每个水罐装的水。一成蒸汽不回水，每秒约少 19 毫升，这些够用三个多小时，比燃料棒的两小时长。
pub(crate) const WATER_ML: u32 = 240_000;

/// 一条管：种类、起点格与它的下一格，相对厂区中心。
pub(crate) type Pipe = (&'static str, [i32; 3], [i32; 3]);

pub(crate) fn pipes() -> Result<Vec<Pipe>, String> {
    DATA.lines()
        .map(|line| {
            let mut parts = line.split(' ');
            let kind = parts.next();
            let n: Vec<i32> = parts.filter_map(|v| v.parse().ok()).collect();
            match (kind, n.as_slice()) {
                (Some(kind), &[a, b, c, x, y, z]) => Ok((kind, [a, b, c], [x, y, z])),
                _ => Err(format!("核电站管道数据有坏行：{line}")),
            }
        })
        .collect()
}

#[cfg(test)]
/// 某一种管的条数。`steam` 是小堆芯到小汽轮机的蒸汽管，条数就是由堆芯供汽的小汽轮机台数；
/// `main` 是大堆芯到大机组的主蒸汽管。
pub(crate) fn fed(kind: &str) -> Result<usize, String> {
    Ok(pipes()?.iter().filter(|p| p.0 == kind).count())
}
