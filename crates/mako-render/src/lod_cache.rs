use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crate::lod_layout::TileKey;
use crate::lod_mesh::{LodPalette, SurfaceSource, TileMesh, build_tile};

#[derive(Debug)]
pub struct LodCache<T> {
    ready: HashMap<TileKey, Arc<T>>,
    active: Vec<TileKey>,
    target: Vec<TileKey>,
    drawn: Vec<(TileKey, Arc<T>)>,
    settled: bool,
}

impl<T> Default for LodCache<T> {
    fn default() -> Self {
        Self {
            ready: HashMap::new(),
            active: Vec::new(),
            target: Vec::new(),
            drawn: Vec::new(),
            settled: false,
        }
    }
}

impl<T> LodCache<T> {
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn retarget(&mut self, plan: Vec<TileKey>) -> Vec<TileKey> {
        self.target = plan;
        self.prune();
        if !self.settled {
            self.rebuild_drawn();
        }
        self.target
            .iter()
            .filter(|key| !self.ready.contains_key(key))
            .copied()
            .collect()
    }

    pub fn wants(&self, key: &TileKey) -> bool {
        self.target.contains(key) || self.active.contains(key)
    }

    pub fn insert(&mut self, key: TileKey, tile: T) -> bool {
        if !self.wants(&key) {
            return false;
        }
        let tile = Arc::new(tile);
        self.ready.insert(key, tile.clone());
        if !self.settled && self.target.contains(&key) {
            self.drawn.retain(|(drawn, _)| *drawn != key);
            self.drawn.push((key, tile));
        }
        true
    }

    pub fn commit(&mut self) -> bool {
        if !self.is_complete() || self.active == self.target {
            return false;
        }
        self.active = self.target.clone();
        self.settled = true;
        self.rebuild_drawn();
        self.prune();
        true
    }

    fn prune(&mut self) {
        let keep: HashSet<&TileKey> = self.active.iter().chain(self.target.iter()).collect();
        self.ready.retain(|key, _| keep.contains(key));
    }

    fn rebuild_drawn(&mut self) {
        let keys = if self.settled {
            &self.active
        } else {
            &self.target
        };
        self.drawn = keys
            .iter()
            .filter_map(|key| self.ready.get(key).map(|tile| (*key, tile.clone())))
            .collect();
    }

    pub fn target(&self) -> &[TileKey] {
        &self.target
    }

    pub fn is_ready(&self, key: &TileKey) -> Option<&T> {
        self.ready.get(key).map(Arc::as_ref)
    }

    pub fn is_complete(&self) -> bool {
        self.target.iter().all(|key| self.ready.contains_key(key))
    }

    pub fn resident(&self) -> usize {
        self.ready.len()
    }

    pub fn drawn(&self) -> &[(TileKey, Arc<T>)] {
        &self.drawn
    }

    pub fn tiles(&self) -> impl Iterator<Item = &T> {
        self.ready.values().map(Arc::as_ref)
    }
}

#[derive(Default)]
struct Queue {
    pending: VecDeque<TileKey>,
    in_flight: HashSet<TileKey>,
    shutdown: bool,
}

struct Shared {
    queue: Mutex<Queue>,
    wake: Condvar,
    build_nanos: AtomicU64,
    built: AtomicU64,
}

pub struct LodWorkers {
    shared: Arc<Shared>,
    source: Arc<dyn SurfaceSource>,
    palette: Option<Arc<LodPalette>>,
    results: Option<Receiver<(TileKey, TileMesh)>>,
    threads: Vec<JoinHandle<()>>,
}

impl LodWorkers {
    pub fn spawn(
        source: Arc<dyn SurfaceSource>,
        palette: Option<Arc<LodPalette>>,
        threads: usize,
    ) -> Self {
        let shared = Arc::new(Shared {
            queue: Mutex::new(Queue::default()),
            wake: Condvar::new(),
            build_nanos: AtomicU64::new(0),
            built: AtomicU64::new(0),
        });
        // Keep completed meshes bounded if the render thread pauses or falls behind.
        let (sender, results) = sync_channel(threads.max(1) * 2);
        let mut workers = Vec::with_capacity(threads.max(1));
        for index in 0..threads.max(1) {
            let worker_shared = shared.clone();
            let worker_source = source.clone();
            let worker_palette = palette.clone();
            let worker_sender = sender.clone();
            match std::thread::Builder::new()
                .name(format!("lod-{index}"))
                .spawn(move || {
                    mako_sysmem::background::lower_current_thread();
                    run_worker(
                        &worker_shared,
                        worker_source.as_ref(),
                        worker_palette.as_deref(),
                        &worker_sender,
                    );
                })
            {
                Ok(worker) => workers.push(worker),
                Err(error) => log::warn!("could not start LOD worker {index}: {error}"),
            }
        }
        if workers.is_empty() {
            log::warn!(
                "no LOD worker threads could be started; building LOD tiles synchronously"
            );
        }
        drop(sender);
        Self {
            shared,
            source,
            palette,
            results: Some(results),
            threads: workers,
        }
    }

    pub fn replace_queue(&self, keys: Vec<TileKey>) {
        let Ok(mut queue) = self.shared.queue.lock() else {
            return;
        };
        queue.pending = keys
            .into_iter()
            .filter(|key| !queue.in_flight.contains(key))
            .collect();
        drop(queue);
        self.shared.wake.notify_all();
    }

    pub fn take(&self, limit: usize) -> Vec<(TileKey, TileMesh)> {
        if self.threads.is_empty() {
            return self.build_inline(limit);
        }
        self.results
            .as_ref()
            .map_or_else(Vec::new, |results| results.try_iter().take(limit).collect())
    }

    pub fn wait_for(&self, timeout: Duration) -> Option<(TileKey, TileMesh)> {
        if self.threads.is_empty() {
            return self.build_inline(1).into_iter().next();
        }
        self.results.as_ref()?.recv_timeout(timeout).ok()
    }

    fn build_inline(&self, limit: usize) -> Vec<(TileKey, TileMesh)> {
        let mut completed = Vec::with_capacity(limit);
        for _ in 0..limit {
            let key = {
                let Ok(mut queue) = self.shared.queue.lock() else {
                    break;
                };
                if queue.shutdown {
                    break;
                }
                let Some(key) = queue.pending.pop_front() else {
                    break;
                };
                queue.in_flight.insert(key);
                key
            };

            let slot = mako_sysmem::background::slot();
            let started = Instant::now();
            let mesh = build_tile(&*self.source, self.palette.as_deref(), &key);
            drop(slot);
            self.shared
                .build_nanos
                .fetch_add(started.elapsed().as_nanos() as u64, Ordering::Relaxed);
            self.shared.built.fetch_add(1, Ordering::Relaxed);

            if let Ok(mut queue) = self.shared.queue.lock() {
                queue.in_flight.remove(&key);
            }
            completed.push((key, mesh));
        }
        completed
    }

    pub fn idle(&self) -> bool {
        self.shared
            .queue
            .lock()
            .is_ok_and(|queue| queue.pending.is_empty() && queue.in_flight.is_empty())
    }

    pub fn build_time(&self) -> Duration {
        Duration::from_nanos(self.shared.build_nanos.load(Ordering::Relaxed))
    }

    pub fn built(&self) -> u64 {
        self.shared.built.load(Ordering::Relaxed)
    }
}

impl Drop for LodWorkers {
    fn drop(&mut self) {
        if let Ok(mut queue) = self.shared.queue.lock() {
            queue.shutdown = true;
            queue.pending.clear();
        }
        self.shared.wake.notify_all();
        // Closing the receiver unblocks workers waiting to send into the bounded channel.
        drop(self.results.take());
        for thread in self.threads.drain(..) {
            let _ = thread.join();
        }
    }
}

fn run_worker(
    shared: &Shared,
    source: &dyn SurfaceSource,
    palette: Option<&LodPalette>,
    sender: &SyncSender<(TileKey, TileMesh)>,
) {
    loop {
        let key = {
            let Ok(mut queue) = shared.queue.lock() else {
                return;
            };
            loop {
                if queue.shutdown {
                    return;
                }
                if let Some(key) = queue.pending.pop_front() {
                    queue.in_flight.insert(key);
                    break key;
                }
                queue = match shared.wake.wait(queue) {
                    Ok(queue) => queue,
                    Err(_) => return,
                };
            }
        };
        let slot = mako_sysmem::background::slot();
        let started = Instant::now();
        let mesh = build_tile(source, palette, &key);
        drop(slot);
        shared
            .build_nanos
            .fetch_add(started.elapsed().as_nanos() as u64, Ordering::Relaxed);
        shared.built.fetch_add(1, Ordering::Relaxed);
        let sent = sender.send((key, mesh)).is_ok();
        if let Ok(mut queue) = shared.queue.lock() {
            queue.in_flight.remove(&key);
        }
        if !sent {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lod_layout::{FarDetail, LodConfig, plan};
    use crate::lod_mesh::SurfaceSample;

    fn key(x: i32) -> TileKey {
        TileKey {
            ring: 0,
            x,
            z: 0,
            cuts: [None; 2],
            voxel: false,
        }
    }

    #[test]
    fn a_new_plan_requests_only_tiles_that_are_not_built() {
        let mut cache = LodCache::<u32>::default();
        assert_eq!(cache.retarget(vec![key(0), key(1)]), vec![key(0), key(1)]);
        cache.insert(key(0), 10);
        assert_eq!(
            cache.retarget(vec![key(0), key(1), key(2)]),
            vec![key(1), key(2)]
        );
    }

    #[test]
    fn the_first_plan_is_drawn_as_tiles_arrive() {
        let mut cache = LodCache::<u32>::default();
        cache.retarget(vec![key(0), key(1)]);
        cache.insert(key(1), 7);
        assert_eq!(cache.drawn().len(), 1);
        assert!(!cache.commit());
        cache.insert(key(0), 8);
        assert!(cache.commit());
        assert_eq!(cache.drawn().len(), 2);
    }

    #[test]
    fn a_moved_camera_keeps_drawing_the_old_set_until_the_new_one_is_complete() {
        let mut cache = LodCache::<u32>::default();
        cache.retarget(vec![key(0), key(1)]);
        cache.insert(key(0), 1);
        cache.insert(key(1), 2);
        assert!(cache.commit());
        cache.retarget(vec![key(1), key(2)]);
        assert!(!cache.commit());
        let drawn: Vec<_> = cache.drawn().iter().map(|(k, _)| k.x).collect();
        assert_eq!(drawn, vec![0, 1]);
        cache.insert(key(2), 3);
        assert!(cache.commit());
        let drawn: Vec<_> = cache.drawn().iter().map(|(k, _)| k.x).collect();
        assert_eq!(drawn, vec![1, 2]);
        assert_eq!(cache.resident(), 2);
    }

    #[test]
    fn a_camera_that_keeps_moving_never_holds_more_than_two_plans() {
        let mut cache = LodCache::<u32>::default();
        cache.retarget(vec![key(0), key(1)]);
        cache.insert(key(0), 0);
        cache.insert(key(1), 1);
        assert!(cache.commit());
        for step in 2..50 {
            cache.retarget(vec![key(step), key(step + 1)]);
            cache.insert(key(step), 0);
            assert!(cache.resident() <= 4, "{}", cache.resident());
        }
        let drawn: Vec<_> = cache.drawn().iter().map(|(k, _)| k.x).collect();
        assert_eq!(drawn, vec![0, 1]);
    }

    #[test]
    fn tiles_nobody_wants_are_refused() {
        let mut cache = LodCache::<u32>::default();
        cache.retarget(vec![key(0)]);
        assert!(!cache.insert(key(9), 1));
        assert_eq!(cache.resident(), 0);
    }

    struct Hills;

    impl SurfaceSource for Hills {
        fn sample(&self, x: i32, z: i32) -> SurfaceSample {
            SurfaceSample {
                height: 60 + (x / 16 + z / 16).rem_euclid(9),
                block: 2,
                data: 0,
                biome: 1,
                water_level: None,
                canopy: None,
            }
        }
    }

    #[test]
    fn tiles_are_built_inline_when_no_worker_thread_can_start() {
        let shared = Arc::new(Shared {
            queue: Mutex::new(Queue::default()),
            wake: Condvar::new(),
            build_nanos: AtomicU64::new(0),
            built: AtomicU64::new(0),
        });
        let (_sender, results) = sync_channel(1);
        let workers = LodWorkers {
            shared,
            source: Arc::new(Hills),
            palette: None,
            results: Some(results),
            threads: Vec::new(),
        };

        workers.replace_queue(vec![key(0), key(1), key(2)]);
        let completed = workers.take(2);

        assert_eq!(completed.len(), 2);
        assert_eq!(workers.built(), 2);
        assert!(!workers.idle());
        assert_eq!(workers.take(2).len(), 1);
        assert!(workers.idle());
    }

    #[test]
    fn dropping_workers_unblocks_a_full_result_channel() {
        let workers = LodWorkers::spawn(Arc::new(Hills), None, 1);
        workers.replace_queue((0..64).map(key).collect());
        let deadline = Instant::now() + Duration::from_secs(5);
        while workers.built() < 3 && Instant::now() < deadline {
            std::thread::yield_now();
        }
        assert!(workers.built() >= 3, "worker did not fill its result channel");
        drop(workers);
    }

    #[test]
    fn workers_build_a_whole_plan_and_a_move_rebuilds_only_the_new_edge() {
        let config = LodConfig {
            chunks: 128,
            near_chunks: 3,
            exact_chunks: 3,
            detail: FarDetail::High,
        };
        let workers = LodWorkers::spawn(Arc::new(Hills), None, 2);
        let mut cache = LodCache::default();
        let first = plan(&config, 0, 0);
        workers.replace_queue(cache.retarget(first.clone()));
        let mut received = 0;
        while !cache.is_complete() {
            let (key, mesh) = workers
                .wait_for(Duration::from_secs(20))
                .expect("workers stalled");
            assert!(cache.insert(key, mesh));
            received += 1;
        }
        assert_eq!(received, first.len());
        assert!(cache.commit());
        let moved = plan(&config, 40, 0);
        let missing = cache.retarget(moved.clone());
        assert!(!missing.is_empty());
        assert!(
            missing.len() * 4 < moved.len(),
            "{} of {}",
            missing.len(),
            moved.len()
        );
        assert_eq!(workers.built() as usize, first.len());
        workers.replace_queue(missing.clone());
        for _ in 0..missing.len() {
            let (key, mesh) = workers
                .wait_for(Duration::from_secs(20))
                .expect("workers stalled");
            cache.insert(key, mesh);
        }
        assert!(cache.commit());
        assert_eq!(cache.drawn().len(), moved.len());
        assert!(workers.build_time() > Duration::ZERO);
    }
}
