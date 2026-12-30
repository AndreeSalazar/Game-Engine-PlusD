//! Typed source dependency graph. Planning only: source bytes are not decoded RAM/VRAM.
use std::collections::BTreeSet;
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    Manifest,
    Geometry,
    Texture,
    Animation,
    Audio,
    Mixed,
    Bundle,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum Demand {
    Boot,
    Near,
    Deferred,
}
#[derive(Clone, Debug)]
pub struct Node {
    pub key: String,
    pub kind: Kind,
    pub bytes: u64,
    pub demand: Demand,
    pub requires: Vec<usize>,
}
#[derive(Debug, PartialEq, Eq)]
pub enum GraphError {
    TooMany,
    Duplicate,
    InvalidDependency,
    Cycle,
    InvalidBudget,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blocked {
    NeedsChunking,
    DependencyBlocked,
}
pub struct Graph {
    nodes: Vec<Node>,
    order: Vec<usize>,
    effective: Vec<Demand>,
}
pub struct Plan {
    pub batches: Vec<Vec<usize>>,
    pub blocked: Vec<(usize, Blocked)>,
}
impl Graph {
    pub fn new(nodes: Vec<Node>) -> Result<Self, GraphError> {
        if nodes.len() > 4096 {
            return Err(GraphError::TooMany);
        }
        let n = nodes.len();
        let mut keys = BTreeSet::new();
        let mut inbound = vec![0usize; n];
        let mut consumers = vec![vec![]; n];
        for (id, node) in nodes.iter().enumerate() {
            if node.key.is_empty() || !keys.insert(node.key.as_str()) {
                return Err(GraphError::Duplicate);
            }
            let mut unique = BTreeSet::new();
            for &dep in &node.requires {
                if dep >= n || dep == id || !unique.insert(dep) {
                    return Err(GraphError::InvalidDependency);
                }
                inbound[id] += 1;
                consumers[dep].push(id);
            }
        }
        let mut ready = (0..n).filter(|&i| inbound[i] == 0).collect::<BTreeSet<_>>();
        let mut order = Vec::with_capacity(n);
        while let Some(id) = ready.pop_first() {
            order.push(id);
            for &next in &consumers[id] {
                inbound[next] -= 1;
                if inbound[next] == 0 {
                    ready.insert(next);
                }
            }
        }
        if order.len() != n {
            return Err(GraphError::Cycle);
        }
        let mut effective = nodes.iter().map(|n| n.demand).collect::<Vec<_>>();
        for &id in order.iter().rev() {
            for &dep in &nodes[id].requires {
                effective[dep] = effective[dep].min(effective[id]);
            }
        }
        Ok(Self {
            nodes,
            order,
            effective,
        })
    }
    pub fn nodes(&self) -> &[Node] {
        &self.nodes
    }
    pub fn effective(&self, id: usize) -> Demand {
        self.effective[id]
    }
    /// One batch is a source-I/O admission wave, not a runtime completion.
    /// Oversized assets are never silently split/decompressed; dependent assets are blocked.
    pub fn plan(&self, source_budget: u64, jobs: usize) -> Result<Plan, GraphError> {
        if source_budget == 0 || jobs == 0 {
            return Err(GraphError::InvalidBudget);
        }
        let n = self.nodes.len();
        let mut blocked = vec![None; n];
        for &id in &self.order {
            blocked[id] = if self.nodes[id].bytes > source_budget {
                Some(Blocked::NeedsChunking)
            } else if self.nodes[id]
                .requires
                .iter()
                .any(|&d| blocked[d].is_some())
            {
                Some(Blocked::DependencyBlocked)
            } else {
                None
            };
        }
        let mut done = vec![false; n];
        let mut batches = Vec::new();
        loop {
            let mut ready = self
                .order
                .iter()
                .copied()
                .filter(|&id| {
                    !done[id]
                        && blocked[id].is_none()
                        && self.nodes[id].requires.iter().all(|&d| done[d])
                })
                .collect::<Vec<_>>();
            ready.sort_by_key(|&id| (self.effective[id], id));
            let Some(&first) = ready.first() else { break };
            let demand = self.effective[first];
            let mut used = 0u64;
            let mut batch = Vec::new();
            for id in ready {
                if self.effective[id] != demand || batch.len() == jobs {
                    break;
                }
                if let Some(next) = used
                    .checked_add(self.nodes[id].bytes)
                    .filter(|&sum| sum <= source_budget)
                {
                    batch.push(id);
                    used = next;
                }
            }
            for &id in &batch {
                done[id] = true;
            }
            batches.push(batch);
        }
        debug_assert!((0..n).all(|i| done[i] || blocked[i].is_some()));
        Ok(Plan {
            batches,
            blocked: blocked
                .into_iter()
                .enumerate()
                .filter_map(|(i, b)| b.map(|v| (i, v)))
                .collect(),
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn node(name: &str, bytes: u64, demand: Demand, requires: &[usize]) -> Node {
        Node {
            key: name.into(),
            kind: Kind::Geometry,
            bytes,
            demand,
            requires: requires.to_vec(),
        }
    }
    #[test]
    fn shared_dep_loaded_once_and_priority_inherited() {
        let g = Graph::new(vec![
            node("shared", 4, Demand::Deferred, &[]),
            node("actor", 6, Demand::Boot, &[0]),
            node("clip", 6, Demand::Near, &[0]),
            node("background", 2, Demand::Deferred, &[]),
        ])
        .unwrap();
        assert_eq!(g.effective(0), Demand::Boot);
        let p = g.plan(8, 2).unwrap();
        assert_eq!(p.batches, vec![vec![0], vec![1], vec![2], vec![3]]);
        assert!(p.blocked.is_empty());
    }
    #[test]
    fn budget_and_dependencies() {
        let g = Graph::new(vec![
            node("texture", 33, Demand::Boot, &[]),
            node("actor", 1, Demand::Boot, &[0]),
            node("sound", 4, Demand::Near, &[]),
            node("mesh", 4, Demand::Near, &[]),
            node("anim", 4, Demand::Near, &[]),
        ])
        .unwrap();
        let p = g.plan(8, 2).unwrap();
        assert_eq!(
            p.blocked,
            vec![(0, Blocked::NeedsChunking), (1, Blocked::DependencyBlocked)]
        );
        assert_eq!(p.batches, vec![vec![2, 3], vec![4]]);
    }
    #[test]
    fn rejects_cycle_and_duplicate() {
        assert!(matches!(
            Graph::new(vec![
                node("a", 1, Demand::Boot, &[1]),
                node("b", 1, Demand::Boot, &[0])
            ]),
            Err(GraphError::Cycle)
        ));
        assert!(matches!(
            Graph::new(vec![
                node("a", 1, Demand::Boot, &[]),
                node("a", 1, Demand::Near, &[])
            ]),
            Err(GraphError::Duplicate)
        ));
        assert!(matches!(
            Graph::new(vec![node("a", 1, Demand::Boot, &[2])]),
            Err(GraphError::InvalidDependency)
        ));
    }
    #[test]
    fn arithmetic_limit_no_overflow() {
        let p = Graph::new(vec![
            node("a", u64::MAX, Demand::Boot, &[]),
            node("b", 1, Demand::Boot, &[]),
        ])
        .unwrap()
        .plan(u64::MAX, 2)
        .unwrap();
        assert_eq!(p.batches, vec![vec![0], vec![1]]);
    }
}
