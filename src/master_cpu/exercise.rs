//! Reproducible synthetic CPU work. No entities, assets or game mutation.
use crate::{
    adaptive::Admission,
    dispatch::{Batch, Pool, Priority, Queue},
    profile::CpuTier,
    simulation::{Detail, Level, Signals, due},
};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Count {
    levels: [u64; 5],
    critical: u64,
    optional: u64,
    checksum: u64,
}
impl Count {
    fn merge(&mut self, r: Self) {
        for (a, b) in self.levels.iter_mut().zip(r.levels) {
            *a += b;
        }
        self.critical += r.critical;
        self.optional += r.optional;
        self.checksum = self.checksum.wrapping_add(r.checksum);
    }
}
fn process(start: u64, end: u64, tier: CpuTier) -> Count {
    let mut c = Count::default();
    for id in start..end {
        let mut state = Level::new(Detail::S4);
        for tick in 0..120 {
            // POV shifts at each 30-tick group. Critical events are independent of camera.
            let view = (tick / 30 + id % 4) % 4;
            let s = Signals {
                critical: id % 100 == 0,
                imminent: id % 13 == 0,
                local: id % 3 == 0,
                future_consequence: id % 7 == 0,
                visible: view == 0,
            };
            let level = state.update(s);
            c.levels[level as usize] += 1;
            if due(level, tier, id, tick) {
                if level == Detail::S0 {
                    c.critical += 1;
                } else {
                    c.optional += 1;
                }
                c.checksum = c
                    .checksum
                    .wrapping_add(id.wrapping_mul(37).wrapping_add(tick));
            }
        }
    }
    c
}
pub fn run(workers: u32, tier: CpuTier) -> Result<(), String> {
    let mut pool = Pool::<Count>::new(workers.min(16)).map_err(|e| e.to_string())?;
    for n in [100u64, 1000, 10000] {
        let start = Instant::now();
        let serial = process(0, n, tier);
        let serial_time = start.elapsed();
        let start = Instant::now();
        let parallel = if workers == 0 {
            process(0, n, tier)
        } else {
            let mut queue = Queue::new(16, 1);
            for id in 0..10 {
                let priority = [
                    Priority::Publication,
                    Priority::UrgentLoad,
                    Priority::LocalDetail,
                    Priority::Speculative,
                ][id as usize % 4];
                queue
                    .push(Batch {
                        id,
                        generation: 1,
                        priority,
                        deadline: 100,
                        estimate_us: 1,
                    })
                    .map_err(|e| format!("{e:?}"))?;
            }
            let mut count = Count::default();
            while queue.len() > 0 || pool.active() > 0 {
                for (batch, result) in pool.collect() {
                    if queue.accepts(batch) {
                        count.merge(result.map_err(|_| "worker panic")?);
                    }
                }
                for batch in queue.drain_ready(
                    0,
                    Admission {
                        workers: pool.idle(),
                        optional_us: 16,
                    },
                ) {
                    let lo = batch.id * n / 10;
                    let hi = (batch.id + 1) * n / 10;
                    if pool
                        .submit(batch, Box::new(move || process(lo, hi, tier)))
                        .is_err()
                    {
                        return Err("unexpected busy worker".into());
                    }
                }
                if pool.active() > 0 {
                    std::thread::sleep(Duration::from_micros(100));
                }
            }
            // After all results arrived, advance invalidates any stale generation.
            if !queue.advance(2) {
                return Err("generation did not advance".into());
            }
            count
        };
        if parallel != serial {
            return Err(format!("mismatch at {n}"));
        }
        println!(
            "synthetic n={n} ticks=120 level_visits={:?} critical={} optional={} checksum={} serial_us={} pool_wall_us={}",
            serial.levels,
            serial.critical,
            serial.optional,
            serial.checksum,
            serial_time.as_micros(),
            start.elapsed().as_micros()
        );
    }
    println!(
        "remote population example: 1,000,000 represented by 1,000 sector counts of 1,000 (arithmetic only; no million actors allocated)"
    );
    println!(
        "route example (illustrative 1600 us overhead): small={:?}; large={:?}",
        crate::dispatch::choose_route(Some(470), Some(1600), workers),
        crate::dispatch::choose_route(Some(4600), Some(1600), workers)
    );
    Ok(())
}
