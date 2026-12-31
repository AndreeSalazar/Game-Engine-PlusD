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

/// Proposed payload waves only. This does not mark any runtime resource ready.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PayloadLimits {
    pub source_bytes: u64,
    pub cpu_bytes: u64,
    pub gpu_bytes: u64,
    pub jobs: usize,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PayloadBlocked {
    UnknownCost,
    NeedsContext,
    NeedsChunking,
    DependencyBlocked,
}
pub struct PayloadPlan {
    pub batches: Vec<Vec<usize>>,
    pub blocked: Vec<(usize, PayloadBlocked)>,
}
impl Graph {
    pub fn plan_payload(
        &self,
        costs: &[Option<crate::payload::Cost>],
        limits: PayloadLimits,
    ) -> Result<PayloadPlan, GraphError> {
        use crate::payload::Scope;
        if costs.len() != self.nodes.len()
            || limits.source_bytes == 0
            || limits.cpu_bytes == 0
            || limits.gpu_bytes == 0
            || limits.jobs == 0
        {
            return Err(GraphError::InvalidBudget);
        }
        let mut blocked = vec![None; self.nodes.len()];
        let mut charge = vec![[0u64; 3]; self.nodes.len()];
        let ceiling = [limits.source_bytes, limits.cpu_bytes, limits.gpu_bytes];
        for &id in &self.order {
            let node = &self.nodes[id];
            let Some(c) = costs[id].filter(|c| c.source_bytes == node.bytes) else {
                blocked[id] = Some(PayloadBlocked::UnknownCost);
                continue;
            };
            let cpu = c
                .candidate_cpu_reservation
                .unwrap_or(c.cpu_payload_bytes)
                .max(c.cpu_payload_bytes);
            if node.bytes > limits.source_bytes
                || cpu > limits.cpu_bytes
                || c.gpu_payload_bytes.is_some_and(|v| v > limits.gpu_bytes)
            {
                blocked[id] = Some(PayloadBlocked::NeedsChunking);
            } else if c.scope == Scope::LowerBound || c.gpu_payload_bytes.is_none() {
                blocked[id] = Some(PayloadBlocked::NeedsContext);
            } else if node.requires.iter().any(|&d| blocked[d].is_some()) {
                blocked[id] = Some(PayloadBlocked::DependencyBlocked);
            } else {
                charge[id] = [node.bytes, cpu, c.gpu_payload_bytes.unwrap_or(0)];
            }
        }
        let mut done = vec![false; self.nodes.len()];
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
            let mut used = [0u64; 3];
            let mut batch = Vec::new();
            for id in ready {
                if self.effective[id] != demand || batch.len() == limits.jobs {
                    break;
                }
                if (0..3).all(|k| {
                    used[k]
                        .checked_add(charge[id][k])
                        .is_some_and(|v| v <= ceiling[k])
                }) {
                    for k in 0..3 {
                        used[k] += charge[id][k];
                    }
                    batch.push(id);
                }
            }
            debug_assert!(!batch.is_empty());
            for &id in &batch {
                done[id] = true;
            }
            batches.push(batch);
        }
        debug_assert!((0..done.len()).all(|i| done[i] || blocked[i].is_some()));
        Ok(PayloadPlan {
            batches,
            blocked: blocked
                .into_iter()
                .enumerate()
                .filter_map(|(i, v)| v.map(|b| (i, b)))
                .collect(),
        })
    }
}
#[cfg(test)]
mod payload_plan_tests {
    use super::*;
    use crate::payload::{Cost, Format, Scope};
    fn node(key: &str, bytes: u64, deps: Vec<usize>) -> Node {
        Node {
            key: key.into(),
            kind: Kind::Texture,
            bytes,
            demand: Demand::Near,
            requires: deps,
        }
    }
    fn cost(source: u64, cpu: u64, gpu: u64) -> Option<Cost> {
        Some(Cost {
            format: Format::Png,
            scope: Scope::KnownPayload,
            source_bytes: source,
            cpu_payload_bytes: cpu,
            gpu_payload_bytes: Some(gpu),
            candidate_cpu_reservation: None,
            pcm: None,
        })
    }
    fn limits() -> PayloadLimits {
        PayloadLimits {
            source_bytes: 100,
            cpu_bytes: 100,
            gpu_bytes: 100,
            jobs: 4,
        }
    }
    #[test]
    fn small_source_cannot_hide_expanded_texture() {
        let g = Graph::new(vec![
            node("large", 1, vec![]),
            node("bundle", 1, vec![0]),
            node("small", 10, vec![]),
        ])
        .unwrap();
        let plan = g
            .plan_payload(
                &[cost(1, 101, 101), cost(1, 1, 1), cost(10, 20, 20)],
                limits(),
            )
            .unwrap();
        assert_eq!(plan.batches, vec![vec![2]]);
        assert_eq!(
            plan.blocked,
            vec![
                (0, PayloadBlocked::NeedsChunking),
                (1, PayloadBlocked::DependencyBlocked)
            ]
        );
    }
    #[test]
    fn lower_bound_and_unknown_block() {
        let g = Graph::new(vec![
            node("vzr", 1, vec![]),
            node("glb", 2, vec![]),
            node("a", 3, vec![0]),
        ])
        .unwrap();
        let mut c = cost(1, 20, 0).unwrap();
        c.scope = Scope::LowerBound;
        let plan = g
            .plan_payload(&[Some(c), None, cost(3, 1, 1)], limits())
            .unwrap();
        assert!(plan.batches.is_empty());
        assert_eq!(
            plan.blocked,
            vec![
                (0, PayloadBlocked::NeedsContext),
                (1, PayloadBlocked::UnknownCost),
                (2, PayloadBlocked::DependencyBlocked)
            ]
        );
    }
    #[test]
    fn simultaneous_cpu_gpu_and_candidate_reservation() {
        let g = Graph::new(vec![
            node("a", 10, vec![]),
            node("b", 10, vec![]),
            node("c", 10, vec![]),
        ])
        .unwrap();
        let mut a = cost(10, 10, 60).unwrap();
        a.candidate_cpu_reservation = Some(90);
        let plan = g
            .plan_payload(&[Some(a), cost(10, 20, 50), cost(10, 10, 50)], limits())
            .unwrap();
        assert_eq!(plan.batches, vec![vec![0], vec![1, 2]]);
        assert!(plan.blocked.is_empty());
    }
}
