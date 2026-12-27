//! 读档时研究表变了：换成现在的表，留下仍然认得的进度。

use crate::system::ResearchSystem;
use mw_research::{DoneSet, Lab, ResearchGraph};

impl ResearchSystem {
    /// 换研究表。已完成且前置链仍完整的节点保留；进行中的题作废，样品退回实验室库存。
    pub(crate) fn adopt(&mut self, text: String, graph: ResearchGraph) {
        let mut kept: Vec<String> = self.lab.done().iter().map(str::to_owned).collect();
        kept.retain(|id| graph.get(id).is_some());
        loop {
            let done: DoneSet = kept.iter().cloned().collect();
            let before = kept.len();
            kept.retain(|id| graph.blocked_by(id, &done).is_empty());
            if kept.len() == before {
                break;
            }
        }
        for &bench in self.benches.keys() {
            let sample = self
                .lab
                .job(bench)
                .and_then(|j| self.graph.get(&j.research))
                .and_then(|n| n.sample.clone());
            if let Some(sample) = sample {
                let have = self.materials.entry(sample).or_insert(0);
                *have = have.saturating_add(1);
            }
        }
        self.benches.clear();
        self.last_pauses.clear();
        self.lab = Lab::with_done(graph.clone(), kept.into_iter().collect());
        self.graph = graph;
        self.graph_text = text;
        self.dirty = true;
    }
}

#[cfg(test)]
mod tests {
    use crate::{codec, system::ResearchSystem};
    use mw_research::{Lab, ResearchGraph};

    fn system(text: &str) -> ResearchSystem {
        let graph = ResearchGraph::parse(text).unwrap();
        let mut system = ResearchSystem::empty();
        system.graph_text = text.into();
        system.lab = Lab::new(graph.clone());
        system.graph = graph;
        system
    }

    #[test]
    fn a_save_with_an_older_table_keeps_progress_and_returns_the_sample() {
        let mut old = system("a|A|10|-|-|-|0\ngone|G|10|y|-|-|0");
        old.lab.enqueue(1, "a").unwrap();
        old.lab.advance(1000, 10, &[]);
        old.lab.enqueue(2, "gone").unwrap();
        old.benches.insert(2, true);
        let current = system("a|A|10|-|-|-|0\nb|B|10|z|a|-|0");
        let bytes = codec::save_state(&old);
        let new = codec::restore_state(&current, 1, 1, &bytes).unwrap();
        assert!(new.lab.done().contains("a"));
        assert!(new.benches.is_empty());
        assert_eq!(new.materials.get("y"), Some(&1));
        assert!(new.graph.get("b").is_some());
    }
}
