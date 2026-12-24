//! 火焰图的数据：按调用关系把样本归并成树。

use crate::hot::Hotspots;

/// 树上一个节点：某条调用路径上的一个函数。
#[derive(Clone, Debug, Default)]
pub struct Flame {
    /// 函数名；根节点为空。
    pub name: String,
    /// 经过这里的样本数。
    pub samples: u64,
    /// 它调用的函数，样本多的在前。
    pub children: Vec<Flame>,
}

impl Flame {
    fn add(&mut self, path: &[String], count: u64) {
        self.samples += count;
        let Some((first, rest)) = path.split_first() else {
            return;
        };
        let at = match self.children.iter().position(|c| &c.name == first) {
            Some(at) => at,
            None => {
                self.children.push(Flame {
                    name: first.clone(),
                    ..Flame::default()
                });
                self.children.len() - 1
            }
        };
        self.children[at].add(rest, count);
    }

    fn sort(&mut self) {
        self.children.sort_by(|a, b| b.samples.cmp(&a.samples));
        self.children.iter_mut().for_each(Flame::sort);
    }
}

impl Hotspots {
    /// 整份采样的调用树，从最外层往里。
    pub fn flame(&self) -> Flame {
        let mut root = Flame::default();
        for sample in &self.profile().samples {
            let mut path: Vec<String> = sample
                .frames
                .iter()
                .enumerate()
                .flat_map(|(depth, frame)| self.names(frame, depth))
                .collect();
            path.reverse();
            root.add(&path, sample.count);
        }
        root.sort();
        root
    }
}
