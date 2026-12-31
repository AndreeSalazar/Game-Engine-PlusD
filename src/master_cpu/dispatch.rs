//! Admission and bounded dispatch for optional batches. Critical tick stays synchronous.
#![forbid(unsafe_code)]
use super::adaptive::Admission;
use std::{
    collections::VecDeque,
    sync::mpsc::{self, Receiver, SyncSender},
    thread::{self, JoinHandle},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Priority {
    Publication,
    UrgentLoad,
    LocalDetail,
    Speculative,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Batch {
    pub id: u64,
    pub generation: u64,
    pub priority: Priority,
    pub deadline: u64,
    // Conservative scheduled estimate, not a guaranteed execution duration.
    pub estimate_us: u32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reject {
    Full,
    Stale,
    Duplicate,
    Invalid,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route {
    Serial,
    Pool,
}
// Estimates supplied by measurements of the specific workload, including
// scheduling overhead. Require at least 10% predicted improvement.
pub fn choose_route(serial_us: Option<u64>, overhead_us: Option<u64>, workers: u32) -> Route {
    let (Some(serial), Some(overhead)) = (serial_us, overhead_us) else {
        return Route::Serial;
    };
    if workers < 2 || serial == 0 || overhead == 0 {
        return Route::Serial;
    }
    let predicted = serial.div_ceil(u64::from(workers)).saturating_add(overhead);
    if u128::from(predicted) * 10 <= u128::from(serial) * 9 {
        Route::Pool
    } else {
        Route::Serial
    }
}
pub struct Queue {
    waiting: VecDeque<Batch>,
    capacity: usize,
    generation: u64,
}
impl Queue {
    pub fn new(capacity: usize, generation: u64) -> Self {
        Self {
            waiting: VecDeque::new(),
            capacity: capacity.min(4096),
            generation,
        }
    }
    pub fn push(&mut self, batch: Batch) -> Result<Option<Batch>, Reject> {
        if batch.generation != self.generation {
            return Err(Reject::Stale);
        }
        if batch.estimate_us == 0 {
            return Err(Reject::Invalid);
        }
        if self.waiting.iter().any(|x| x.id == batch.id) {
            return Err(Reject::Duplicate);
        }
        let mut displaced = None;
        if self.waiting.len() >= self.capacity {
            // Only speculative batches may be displaced; return the exact ID
            // to the owner for cancellation/accounting.
            if batch.priority < Priority::Speculative
                && self
                    .waiting
                    .back()
                    .is_some_and(|b| b.priority == Priority::Speculative)
            {
                displaced = self.waiting.pop_back();
            } else {
                return Err(Reject::Full);
            }
        }
        // Priority then deadline, then ID. Never depend on completion order.
        let key = |b: &Batch| (b.priority, b.deadline, b.id);
        let index = self
            .waiting
            .iter()
            .position(|b| key(b) > key(&batch))
            .unwrap_or(self.waiting.len());
        self.waiting.insert(index, batch);
        Ok(displaced)
    }
    pub fn advance(&mut self, generation: u64) -> bool {
        if generation <= self.generation {
            return false;
        }
        self.generation = generation;
        self.waiting.clear();
        true
    }
    // This is admission only. A caller must return any batch not dispatched.
    pub fn drain_ready(&mut self, now: u64, quota: Admission) -> Vec<Batch> {
        self.waiting.retain(|b| b.deadline >= now);
        let mut ready = Vec::new();
        let mut remaining = quota.optional_us;
        // Strict priority preserves head-of-line: no cheap speculative job
        // can leapfrog a higher-priority job which needs the next frame.
        while ready.len() < quota.workers as usize {
            let Some(b) = self.waiting.front() else { break };
            if b.estimate_us > remaining {
                break;
            }
            remaining -= b.estimate_us;
            if let Some(b) = self.waiting.pop_front() {
                ready.push(b);
            }
        }
        ready
    }
    pub fn accepts(&self, batch: Batch) -> bool {
        batch.generation == self.generation
    }
    pub fn len(&self) -> usize {
        self.waiting.len()
    }
}

// One persistent sleeping worker per admitted slot, not per entity.
// Each worker has a one-element inbox. The owner dispatches only into idle slots.
// Result collection is nonblocking and deterministic by ID within the collected set.
type Task<T> = Box<dyn FnOnce() -> T + Send + 'static>;
struct Work<T> {
    batch: Batch,
    task: Task<T>,
}
struct Worker<T> {
    inbox: Option<SyncSender<Work<T>>>,
    out: Receiver<(Batch, thread::Result<T>)>,
    handle: Option<JoinHandle<()>>,
    busy: bool,
}
impl<T> Drop for Worker<T> {
    fn drop(&mut self) {
        self.inbox.take();
        // At most one outstanding result in a dedicated capacity-1 channel,
        // so closing cannot deadlock on an unread send.
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}
pub struct Pool<T> {
    workers: Vec<Worker<T>>,
}
impl<T: Send + 'static> Pool<T> {
    pub fn new(count: u32) -> std::io::Result<Self> {
        if count > 16 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "worker cap",
            ));
        }
        let mut workers = Vec::new();
        for id in 0..count {
            let (tx, rx) = mpsc::sync_channel::<Work<T>>(1);
            let (result, out) = mpsc::sync_channel(1);
            let handle = thread::Builder::new()
                .name(format!("plusd-master-{id}"))
                .spawn(move || {
                    while let Ok(work) = rx.recv() {
                        let value =
                            std::panic::catch_unwind(std::panic::AssertUnwindSafe(work.task));
                        if result.send((work.batch, value)).is_err() {
                            break;
                        }
                    }
                })?;
            workers.push(Worker {
                inbox: Some(tx),
                out,
                handle: Some(handle),
                busy: false,
            });
        }
        Ok(Self { workers })
    }
    pub fn idle(&self) -> u32 {
        self.workers.iter().filter(|w| !w.busy).count() as u32
    }
    pub fn active(&self) -> u32 {
        self.workers.len() as u32 - self.idle()
    }
    pub fn submit(&mut self, batch: Batch, task: Task<T>) -> Result<(), Task<T>> {
        let Some(w) = self.workers.iter_mut().find(|w| !w.busy) else {
            return Err(task);
        };
        let Some(tx) = w.inbox.as_ref() else {
            return Err(task);
        };
        match tx.try_send(Work { batch, task }) {
            Ok(()) => {
                w.busy = true;
                Ok(())
            }
            Err(mpsc::TrySendError::Full(work) | mpsc::TrySendError::Disconnected(work)) => {
                Err(work.task)
            }
        }
    }
    pub fn collect(&mut self) -> Vec<(Batch, thread::Result<T>)> {
        let mut ready = Vec::new();
        for w in &mut self.workers {
            if w.busy
                && let Ok(value) = w.out.try_recv()
            {
                w.busy = false;
                ready.push(value);
            }
        }
        ready.sort_unstable_by_key(|(b, _)| b.id);
        ready
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn batch(id: u64, priority: Priority, estimate_us: u32) -> Batch {
        Batch {
            id,
            generation: 1,
            priority,
            deadline: 10,
            estimate_us,
        }
    }
    #[test]
    fn route_requires_measured_gain() {
        for small in [50, 470, 1000] {
            assert_eq!(choose_route(Some(small), Some(1600), 4), Route::Serial);
        }
        assert_eq!(choose_route(Some(4600), Some(1600), 4), Route::Pool);
        assert_eq!(choose_route(Some(4600), None, 4), Route::Serial);
        assert_eq!(choose_route(Some(4600), Some(1600), 1), Route::Serial);
        assert_eq!(
            choose_route(Some(u64::MAX), Some(u64::MAX), 16),
            Route::Serial
        );
    }
    #[test]
    fn order_budget_and_saturation() {
        let mut q = Queue::new(3, 1);
        q.push(batch(3, Priority::Speculative, 1)).unwrap();
        q.push(batch(2, Priority::LocalDetail, 6)).unwrap();
        q.push(batch(1, Priority::UrgentLoad, 4)).unwrap();
        assert_eq!(
            q.push(batch(4, Priority::Speculative, 1)),
            Err(Reject::Full)
        );
        assert_eq!(
            q.drain_ready(
                1,
                Admission {
                    workers: 3,
                    optional_us: 9
                }
            )
            .iter()
            .map(|b| b.id)
            .collect::<Vec<_>>(),
            vec![1]
        );
        assert_eq!(
            q.drain_ready(
                1,
                Admission {
                    workers: 2,
                    optional_us: 7
                }
            )
            .iter()
            .map(|b| b.id)
            .collect::<Vec<_>>(),
            vec![2, 3]
        );
        assert_eq!(q.len(), 0);
    }
    #[test]
    fn urgent_replaces_only_speculative() {
        let mut q = Queue::new(2, 1);
        q.push(batch(3, Priority::Speculative, 1)).unwrap();
        q.push(batch(2, Priority::LocalDetail, 1)).unwrap();
        assert_eq!(
            q.push(batch(1, Priority::UrgentLoad, 1)),
            Ok(Some(batch(3, Priority::Speculative, 1)))
        );
        assert_eq!(
            q.push(batch(4, Priority::Publication, 1)),
            Err(Reject::Full)
        );
    }
    #[test]
    fn duplicate_invalid_and_expired() {
        let mut q = Queue::new(2, 1);
        let b = batch(1, Priority::LocalDetail, 3);
        q.push(b).unwrap();
        assert_eq!(q.push(b), Err(Reject::Duplicate));
        assert_eq!(
            q.push(batch(2, Priority::LocalDetail, 0)),
            Err(Reject::Invalid)
        );
        assert!(
            q.drain_ready(
                11,
                Admission {
                    workers: 2,
                    optional_us: 10
                }
            )
            .is_empty()
        );
        assert_eq!(q.len(), 0);
    }
    #[test]
    fn generations_cancel_waiting_and_reject_late() {
        let mut q = Queue::new(2, 1);
        let b = batch(1, Priority::Publication, 3);
        q.push(b).unwrap();
        assert!(q.advance(2));
        assert!(!q.accepts(b));
        assert_eq!(q.len(), 0);
        assert_eq!(q.push(b), Err(Reject::Stale));
        assert!(!q.advance(1));
    }
    #[test]
    fn pool_zero_and_bounded() {
        let mut p = Pool::<u64>::new(0).unwrap();
        assert!(
            p.submit(batch(1, Priority::LocalDetail, 1), Box::new(|| 1))
                .is_err()
        );
        assert!(Pool::<u64>::new(17).is_err());
    }
    #[test]
    fn worker_equivalence_and_no_overwrite() {
        for n in [1, 4] {
            let mut p = Pool::new(n).unwrap();
            let mut result = Vec::new();
            for i in 0..100u64 {
                while p.idle() == 0 {
                    result.extend(p.collect());
                    thread::yield_now();
                }
                assert!(
                    p.submit(
                        batch(i, Priority::LocalDetail, 10),
                        Box::new(move || i.wrapping_mul(37))
                    )
                    .is_ok()
                );
            }
            while p.active() > 0 {
                result.extend(p.collect());
                thread::yield_now();
            }
            result.sort_unstable_by_key(|(b, _)| b.id);
            assert_eq!(result.len(), 100);
            for (i, (b, v)) in result.into_iter().enumerate() {
                assert_eq!(b.id, i as u64);
                assert_eq!(v.unwrap(), b.id * 37);
            }
        }
    }
    #[test]
    fn failure_report_and_reuse() {
        let mut p = Pool::<u64>::new(1).unwrap();
        assert!(
            p.submit(
                batch(0, Priority::Publication, 1),
                Box::new(|| panic!("synthetic failure"))
            )
            .is_ok()
        );
        let mut result = Vec::new();
        while p.active() > 0 {
            result.extend(p.collect());
            thread::yield_now();
        }
        assert!(result.pop().unwrap().1.is_err());
        assert_eq!(p.idle(), 1);
        assert!(
            p.submit(batch(1, Priority::Publication, 1), Box::new(|| 42))
                .is_ok()
        );
        while p.active() > 0 {
            result.extend(p.collect());
            thread::yield_now();
        }
        assert_eq!(result.pop().unwrap().1.unwrap(), 42);
    }
}
