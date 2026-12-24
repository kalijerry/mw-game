//! 从 `flow_view` 拆出：`bom_summary`、`graph_with_stock`、`graph` 等。

use super::*;

impl FlowView {
    /// 基于统一只读 [`IngredientPool`] 求解当前目标的完整 [`BomSummary`]。
    pub fn bom_summary(&self, reg: &ItemRegistry, pool: &IngredientPool) -> BomSummary {
        let targets = [BomTarget::new(self.book.res_key(self.target), self.count)];
        let opts = BomOptions {
            reuse_held_intermediates: self.reuse_held,
            max_depth: mw_items::bom::DEFAULT_MAX_DEPTH,
        };
        solve_targets(&self.book, reg, &targets, &self.preferred, pool, opts)
    }

    pub(super) fn graph_with_stock(&self, stock: &dyn Fn(&Res) -> u64) -> Graph {
        let choices = self.effective_choices();
        let src: &dyn Fn(&Res) -> u64 = if self.reuse_held { stock } else { &|_| 0 };
        self.book.graph(self.target, self.count, &choices, src)
    }

    pub(super) fn graph(&self, inv: &Inventory) -> Graph {
        if let Some(pool) = &self.pool_override {
            let stock = |r: &Res| {
                self.book
                    .id(r)
                    .map_or(0, |id| pool.total(self.book.res_key(id)))
            };
            self.graph_with_stock(&stock)
        } else {
            let stock = |r: &Res| match r {
                Res::Item(i) => u64::from(inv.count(*i)),
                Res::Fluid(_) => 0,
            };
            self.graph_with_stock(&stock)
        }
    }

    pub(super) fn expanded(&self, graph: &Graph) -> Vec<bool> {
        let mut depth = vec![u32::MAX; graph.nodes.len()];
        depth[0] = 0;
        for &i in &graph.order {
            for e in &graph.nodes[i].inputs {
                depth[e.from] = depth[e.from].min(depth[i].saturating_add(1));
            }
        }
        let small = graph.nodes.len() <= AUTO_ALL;
        graph
            .nodes
            .iter()
            .zip(depth)
            .map(|(n, d)| self.all || (small || d < AUTO_DEPTH) != self.toggled.contains(&n.res))
            .collect()
    }

    pub(super) fn scene(&self, inv: &Inventory) -> Scene {
        self.scene_from_graph(self.graph(inv))
    }

    pub(super) fn scene_from_graph(&self, graph: Graph) -> Scene {
        let expanded = self.expanded(&graph);
        let layout = layout::layout(&graph, &expanded);
        let camera = self.camera.unwrap_or_else(|| self.fit(&layout, 0.6));
        Scene {
            graph,
            layout,
            camera,
            expanded,
        }
    }

    pub(super) fn fit(&self, l: &Layout, least: f32) -> Camera {
        let (w, h) = (self.size.0 - 32.0, self.size.1 - HEADER - 40.0);
        let zoom = (w / l.width).min(h / l.height).clamp(least, 1.4);
        let x = ((self.size.0 - l.width * zoom) / 2.0).max(16.0);
        let y = HEADER + 8.0 + ((h - l.height * zoom) / 2.0).max(0.0);
        Camera { zoom, x, y }
    }

    pub(super) fn retarget(&mut self, res: usize) {
        self.target = res;
        self.picker = None;
        self.toggled.clear();
        self.all = false;
        self.camera = None;
    }
}
