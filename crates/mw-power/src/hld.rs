//! Iterative Heavy-Light Decomposition over tree components.

use crate::component::ComponentGraph;

impl ComponentGraph {
    pub(crate) fn build_hld(&mut self) {
        let mut total = 0;
        for c in 0..self.comp_count {
            if self.is_tree[c] && self.comp_node_count[c] > 1 {
                self.tree_offset[c] = total;
                self.tree_len[c] = self.comp_node_count[c];
                total += self.comp_node_count[c];
            }
        }
        if total == 0 {
            return;
        }
        self.parent_node = vec![usize::MAX; total];
        self.parent_edge = vec![usize::MAX; total];
        self.depth = vec![0; total];
        self.head = vec![0; total];
        self.pos = vec![0; total];
        self.edge_at_pos = vec![usize::MAX; total];
        let (mut order, mut size, mut heavy, mut stack) =
            (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for c in 0..self.comp_count {
            let len = self.tree_len[c];
            if len == 0 {
                continue;
            }
            let (base, noff) = (self.tree_offset[c], self.comp_node_offset[c]);
            order.clear();
            order.push(0usize);
            for i in 0..len {
                let u = order[i];
                let (pu, du) = (self.parent_node[base + u], self.depth[base + u]);
                let g = noff + u;
                for k in self.csr_head[g]..self.csr_head[g + 1] {
                    let v = self.csr_to[k];
                    if v != pu {
                        self.parent_node[base + v] = u;
                        self.parent_edge[base + v] = self.csr_edge[k];
                        self.depth[base + v] = du + 1;
                        order.push(v);
                    }
                }
            }
            size.clear();
            size.resize(len, 1usize);
            heavy.clear();
            heavy.resize(len, usize::MAX);
            for &u in order.iter().rev() {
                let pu = self.parent_node[base + u];
                if pu != usize::MAX {
                    size[pu] += size[u];
                    if heavy[pu] == usize::MAX || size[u] > size[heavy[pu]] {
                        heavy[pu] = u;
                    }
                }
            }
            let mut timer = 0usize;
            stack.clear();
            stack.push((0usize, 0usize));
            while let Some((u, h)) = stack.pop() {
                self.head[base + u] = h;
                self.pos[base + u] = timer;
                if u != 0 {
                    self.edge_at_pos[base + timer] = self.parent_edge[base + u];
                }
                timer += 1;
                let (hv, pu, g) = (heavy[u], self.parent_node[base + u], noff + u);
                for k in self.csr_head[g]..self.csr_head[g + 1] {
                    let v = self.csr_to[k];
                    if v != pu && v != hv {
                        stack.push((v, v));
                    }
                }
                if hv != usize::MAX {
                    stack.push((hv, h));
                }
            }
        }
    }
}
