use crate::{
    chunk::{Chunk, ChunkPos},
    mesh::{greedy_mesh, MeshData},
    terrain::TerrainGenerator,
};
use crossbeam_channel::{bounded, Receiver, Sender, TryRecvError, TrySendError};
use std::{
    collections::HashSet,
    sync::{Arc, Mutex},
    thread::{self, JoinHandle, ThreadId},
    time::{Duration, Instant},
};

#[derive(Debug)]
pub struct ChunkBuild {
    pub pos: ChunkPos,
    pub chunk: Chunk,
    pub mesh: MeshData,
    pub generation_time: Duration,
    pub worker_thread: ThreadId,
}

pub struct StreamWorkerPool {
    request_tx: Option<Sender<ChunkJob>>,
    result_rx: Receiver<ChunkBuild>,
    pending: Arc<Mutex<HashSet<ChunkPos>>>,
    workers: Vec<JoinHandle<()>>,
}

enum ChunkJob {
    Generate(ChunkPos),
    Remesh(Chunk),
}

impl StreamWorkerPool {
    pub fn new(seed: u64, worker_count: usize, queue_capacity: usize) -> Self {
        let worker_count = worker_count.max(1);
        let queue_capacity = queue_capacity.max(worker_count);
        let (request_tx, request_rx) = bounded::<ChunkJob>(queue_capacity);
        let (result_tx, result_rx) = bounded::<ChunkBuild>(queue_capacity);
        let pending = Arc::new(Mutex::new(HashSet::with_capacity(queue_capacity * 2)));
        let generator = Arc::new(TerrainGenerator::new(seed));
        let mut workers = Vec::with_capacity(worker_count);

        for index in 0..worker_count {
            let requests = request_rx.clone();
            let results = result_tx.clone();
            let generator = Arc::clone(&generator);
            let worker_pending = Arc::clone(&pending);
            let builder = thread::Builder::new().name(format!("chunk-worker-{index}"));
            workers.push(
                builder
                    .spawn(move || {
                        while let Ok(job) = requests.recv() {
                            let started = Instant::now();
                            let (pos, chunk) = match job {
                                ChunkJob::Generate(pos) => {
                                    (pos, generator.generate_chunk(pos))
                                }
                                ChunkJob::Remesh(chunk) => (chunk.pos(), chunk),
                            };
                            let (origin_x, origin_z) = pos.world_origin();
                            let mesh = greedy_mesh(&chunk, |x, y, z| {
                                generator.block_at(origin_x + x, y, origin_z + z)
                            });
                            let build = ChunkBuild {
                                pos,
                                chunk,
                                mesh,
                                generation_time: started.elapsed(),
                                worker_thread: thread::current().id(),
                            };
                            if results.try_send(build).is_err() {
                                // A bounded result queue protects frame consistency and memory.
                                // Dropped results are eligible for a later request.
                                worker_pending
                                    .lock()
                                    .expect("pending set poisoned")
                                    .remove(&pos);
                            }
                        }
                    })
                    .expect("chunk worker thread should start"),
            );
        }
        drop(result_tx);

        Self {
            request_tx: Some(request_tx),
            result_rx,
            pending,
            workers,
        }
    }

    pub fn request(&self, pos: ChunkPos) -> bool {
        let mut pending = self.pending.lock().expect("pending set poisoned");
        if !pending.insert(pos) {
            return false;
        }
        let Some(sender) = &self.request_tx else {
            pending.remove(&pos);
            return false;
        };
        match sender.try_send(ChunkJob::Generate(pos)) {
            Ok(()) => true,
            Err(TrySendError::Full(_) | TrySendError::Disconnected(_)) => {
                pending.remove(&pos);
                false
            }
        }
    }

    pub fn request_remesh(&self, chunk: Chunk) -> bool {
        let pos = chunk.pos();
        let mut pending = self.pending.lock().expect("pending set poisoned");
        if !pending.insert(pos) {
            return false;
        }
        let Some(sender) = &self.request_tx else {
            pending.remove(&pos);
            return false;
        };
        match sender.try_send(ChunkJob::Remesh(chunk)) {
            Ok(()) => true,
            Err(TrySendError::Full(_) | TrySendError::Disconnected(_)) => {
                pending.remove(&pos);
                false
            }
        }
    }

    pub fn try_recv(&self) -> Option<ChunkBuild> {
        match self.result_rx.try_recv() {
            Ok(build) => {
                self.pending
                    .lock()
                    .expect("pending set poisoned")
                    .remove(&build.pos);
                Some(build)
            }
            Err(TryRecvError::Empty | TryRecvError::Disconnected) => None,
        }
    }

    pub fn pending_len(&self) -> usize {
        self.pending.lock().expect("pending set poisoned").len()
    }
}

impl Drop for StreamWorkerPool {
    fn drop(&mut self) {
        self.request_tx.take();
        for worker in self.workers.drain(..) {
            let _ = worker.join();
        }
    }
}

pub fn prioritized_chunks(center: ChunkPos, radius: i32, forward: [f32; 2]) -> Vec<ChunkPos> {
    let mut chunks = Vec::with_capacity(((radius * 2 + 1).pow(2)) as usize);
    for dz in -radius..=radius {
        for dx in -radius..=radius {
            if dx * dx + dz * dz <= radius * radius {
                chunks.push(ChunkPos::new(center.x + dx, center.z + dz));
            }
        }
    }
    let forward_length = (forward[0] * forward[0] + forward[1] * forward[1])
        .sqrt()
        .max(0.001);
    let normalized = [forward[0] / forward_length, forward[1] / forward_length];
    chunks.sort_by(|a, b| {
        let score = |pos: &ChunkPos| {
            let dx = pos.x - center.x;
            let dz = pos.z - center.z;
            let distance = (dx * dx + dz * dz) as f32;
            let forward_bias = dx as f32 * normalized[0] + dz as f32 * normalized[1];
            distance * 100.0 - forward_bias * 24.0
        };
        score(a).total_cmp(&score(b))
    });
    chunks
}
