use crate::{
    block::Block,
    chunk::{BlockPos, Chunk, ChunkPos, CHUNK_HEIGHT, CHUNK_SIZE},
    terrain::TerrainGenerator,
};
use std::collections::{HashMap, HashSet};

pub struct World {
    seed: u64,
    generator: TerrainGenerator,
    chunks: HashMap<ChunkPos, Chunk>,
    overrides: HashMap<BlockPos, Block>,
    dirty_chunks: HashSet<ChunkPos>,
}

impl World {
    pub fn new(seed: u64) -> Self {
        Self {
            seed,
            generator: TerrainGenerator::new(seed),
            chunks: HashMap::new(),
            overrides: HashMap::new(),
            dirty_chunks: HashSet::new(),
        }
    }

    pub fn seed(&self) -> u64 {
        self.seed
    }

    pub fn insert_chunk(&mut self, mut chunk: Chunk) {
        let pos = chunk.pos();
        for (&world_pos, &block) in self
            .overrides
            .iter()
            .filter(|(world_pos, _)| world_pos.chunk_pos() == pos)
        {
            if (0..CHUNK_HEIGHT as i32).contains(&world_pos.y) {
                let (x, y, z) = world_pos.local();
                chunk.set(x, y, z, block);
            }
        }
        self.chunks.insert(pos, chunk);
    }

    pub fn remove_chunk(&mut self, pos: ChunkPos) -> Option<Chunk> {
        self.chunks.remove(&pos)
    }

    pub fn chunk(&self, pos: ChunkPos) -> Option<&Chunk> {
        self.chunks.get(&pos)
    }

    pub fn loaded_chunk_count(&self) -> usize {
        self.chunks.len()
    }

    pub fn get_block(&self, pos: BlockPos) -> Block {
        if !(0..CHUNK_HEIGHT as i32).contains(&pos.y) {
            return Block::Air;
        }
        if let Some(block) = self.overrides.get(&pos) {
            return *block;
        }
        let chunk_pos = pos.chunk_pos();
        if let Some(chunk) = self.chunks.get(&chunk_pos) {
            let (x, y, z) = pos.local();
            return chunk.get(x, y, z);
        }
        self.generator.block_at(pos.x, pos.y, pos.z)
    }

    pub fn set_block(&mut self, pos: BlockPos, block: Block) {
        if !(0..CHUNK_HEIGHT as i32).contains(&pos.y) {
            return;
        }
        self.overrides.insert(pos, block);
        let chunk_pos = pos.chunk_pos();
        if let Some(chunk) = self.chunks.get_mut(&chunk_pos) {
            let (x, y, z) = pos.local();
            chunk.set(x, y, z, block);
        }
        self.mark_edit_dirty(pos);
    }

    pub fn overrides(&self) -> &HashMap<BlockPos, Block> {
        &self.overrides
    }

    pub fn replace_overrides(&mut self, overrides: HashMap<BlockPos, Block>) {
        self.overrides = overrides;
        self.dirty_chunks.extend(self.chunks.keys().copied());
    }

    pub fn override_count(&self) -> usize {
        self.overrides.len()
    }

    pub fn take_dirty_chunks(&mut self) -> HashSet<ChunkPos> {
        std::mem::take(&mut self.dirty_chunks)
    }

    fn mark_edit_dirty(&mut self, pos: BlockPos) {
        let chunk = pos.chunk_pos();
        self.dirty_chunks.insert(chunk);
        let (x, _, z) = pos.local();
        if x == 0 {
            self.dirty_chunks.insert(ChunkPos::new(chunk.x - 1, chunk.z));
        }
        if x == CHUNK_SIZE - 1 {
            self.dirty_chunks.insert(ChunkPos::new(chunk.x + 1, chunk.z));
        }
        if z == 0 {
            self.dirty_chunks.insert(ChunkPos::new(chunk.x, chunk.z - 1));
        }
        if z == CHUNK_SIZE - 1 {
            self.dirty_chunks.insert(ChunkPos::new(chunk.x, chunk.z + 1));
        }
    }
}

