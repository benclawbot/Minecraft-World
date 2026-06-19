use crate::{
    block::Block,
    chunk::{Chunk, ChunkPos, CHUNK_HEIGHT, CHUNK_SIZE},
};

#[derive(Clone, Debug)]
pub struct TerrainGenerator {
    seed: u64,
}

impl TerrainGenerator {
    pub const SEA_LEVEL: i32 = 43;

    pub const fn new(seed: u64) -> Self {
        Self { seed }
    }

    pub const fn seed(&self) -> u64 {
        self.seed
    }

    pub fn height_at(&self, x: i32, z: i32) -> i32 {
        let xf = x as f64;
        let zf = z as f64;
        let continent = self.fbm(xf, zf, 520.0, 4, 0xA1);
        let erosion = self.fbm(xf, zf, 170.0, 3, 0xB7);
        let ridge_field = 1.0 - self.fbm(xf, zf, 105.0, 4, 0xC3).abs();
        let mountain_mask = smoothstep(-0.18, 0.58, continent);
        let mountain = mountain_mask * ridge_field.max(0.0).powf(2.15) * 58.0;
        let broad_valley = (1.0 - self.fbm(xf, zf, 310.0, 2, 0xD9).abs()).powf(4.0);
        let plateau_field = self.fbm(xf, zf, 235.0, 3, 0xE5);
        let plateau = if plateau_field > 0.42 {
            ((plateau_field - 0.42) * 16.0).round() * 1.8
        } else {
            0.0
        };

        let mut height =
            54.0 + continent * 12.0 + erosion * 5.0 + mountain + plateau - broad_valley * 9.0;

        let river_distance = self.river_distance(xf, zf);
        if river_distance < 0.085 {
            let channel = smoothstep(0.085, 0.0, river_distance);
            let river_floor = (Self::SEA_LEVEL - 3) as f64 + erosion * 1.5;
            height = lerp(height, river_floor, channel);
        }

        height.round().clamp(3.0, (CHUNK_HEIGHT - 3) as f64) as i32
    }

    pub fn is_river(&self, x: i32, z: i32) -> bool {
        self.river_distance(x as f64, z as f64) < 0.07
    }

    pub fn generate_chunk(&self, pos: ChunkPos) -> Chunk {
        let mut chunk = Chunk::new(pos);
        let (origin_x, origin_z) = pos.world_origin();

        for local_z in 0..CHUNK_SIZE {
            for local_x in 0..CHUNK_SIZE {
                let world_x = origin_x + local_x as i32;
                let world_z = origin_z + local_z as i32;
                let height = self.height_at(world_x, world_z);
                let surface = self.surface_block(world_x, world_z, height);

                for y in 0..=height as usize {
                    let depth = height - y as i32;
                    let block = if y == 0 || depth > 4 {
                        Block::Stone
                    } else if depth == 0 {
                        surface
                    } else if surface == Block::Sand {
                        Block::Sand
                    } else {
                        Block::Dirt
                    };
                    chunk.set(local_x, y, local_z, block);
                }

                if height < Self::SEA_LEVEL {
                    for y in (height + 1)..=Self::SEA_LEVEL {
                        chunk.set(local_x, y as usize, local_z, Block::Water);
                    }
                }
            }
        }

        self.place_trees(&mut chunk);
        chunk
    }

    pub fn block_at(&self, x: i32, y: i32, z: i32) -> Block {
        if !(0..CHUNK_HEIGHT as i32).contains(&y) {
            return Block::Air;
        }
        let height = self.height_at(x, z);
        if y > height {
            return if y <= Self::SEA_LEVEL {
                Block::Water
            } else {
                Block::Air
            };
        }
        if y == 0 || height - y > 4 {
            Block::Stone
        } else if y == height {
            self.surface_block(x, z, height)
        } else if self.surface_block(x, z, height) == Block::Sand {
            Block::Sand
        } else {
            Block::Dirt
        }
    }

    fn surface_block(&self, x: i32, z: i32, height: i32) -> Block {
        if height <= Self::SEA_LEVEL + 2 {
            Block::Sand
        } else {
            let cold = self.value_noise(x as f64, z as f64, 600.0, 0xF1);
            if height > 91 || (height > 78 && cold < -0.3) {
                Block::Snow
            } else {
                Block::Grass
            }
        }
    }

    fn place_trees(&self, chunk: &mut Chunk) {
        let (origin_x, origin_z) = chunk.pos().world_origin();
        for root_z in (origin_z - 2)..=(origin_z + CHUNK_SIZE as i32 + 1) {
            for root_x in (origin_x - 2)..=(origin_x + CHUNK_SIZE as i32 + 1) {
                if !self.should_place_tree(root_x, root_z) {
                    continue;
                }
                let root_y = self.height_at(root_x, root_z) + 1;
                let trunk_height = 4 + (hash2(self.seed ^ 0x7172, root_x, root_z) % 3) as i32;

                for y in root_y..(root_y + trunk_height) {
                    set_world_if_inside(chunk, root_x, y, root_z, Block::Wood);
                }
                let crown_y = root_y + trunk_height - 1;
                for dz in -2_i32..=2 {
                    for dx in -2_i32..=2 {
                        for dy in -1_i32..=2 {
                            let manhattan = dx.abs() + dz.abs() + (dy - 1).abs();
                            if manhattan <= 4
                                && hash2(
                                    self.seed ^ 0x8A91,
                                    root_x + dx,
                                    root_z + dz + dy * 31,
                                ) % 7
                                    != 0
                            {
                                set_world_if_inside(
                                    chunk,
                                    root_x + dx,
                                    crown_y + dy,
                                    root_z + dz,
                                    Block::Leaves,
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    fn should_place_tree(&self, x: i32, z: i32) -> bool {
        let height = self.height_at(x, z);
        if !(Self::SEA_LEVEL + 3..82).contains(&height) || self.is_river(x, z) {
            return false;
        }
        let slope = (self.height_at(x + 1, z) - height)
            .abs()
            .max((self.height_at(x, z + 1) - height).abs());
        slope <= 2 && hash2(self.seed ^ 0x5EED, x, z).is_multiple_of(89)
    }

    fn river_distance(&self, x: f64, z: f64) -> f64 {
        let warp_x = self.value_noise(x, z, 175.0, 0x31) * 72.0;
        let warp_z = self.value_noise(x, z, 175.0, 0x47) * 72.0;
        self.value_noise(x + warp_x, z + warp_z, 265.0, 0x59)
            .abs()
    }

    fn fbm(&self, x: f64, z: f64, scale: f64, octaves: usize, salt: u64) -> f64 {
        let mut amplitude = 1.0;
        let mut frequency = 1.0;
        let mut sum = 0.0;
        let mut normalization = 0.0;
        for octave in 0..octaves {
            sum += self.value_noise(
                x * frequency,
                z * frequency,
                scale,
                salt.wrapping_add(octave as u64 * 0x9E37),
            ) * amplitude;
            normalization += amplitude;
            amplitude *= 0.5;
            frequency *= 2.03;
        }
        sum / normalization
    }

    fn value_noise(&self, x: f64, z: f64, scale: f64, salt: u64) -> f64 {
        let x = x / scale;
        let z = z / scale;
        let x0 = x.floor() as i32;
        let z0 = z.floor() as i32;
        let tx = fade(x - x.floor());
        let tz = fade(z - z.floor());
        let seed = self.seed ^ salt.rotate_left(17);
        let a = hash_unit(seed, x0, z0);
        let b = hash_unit(seed, x0 + 1, z0);
        let c = hash_unit(seed, x0, z0 + 1);
        let d = hash_unit(seed, x0 + 1, z0 + 1);
        lerp(lerp(a, b, tx), lerp(c, d, tx), tz)
    }
}

fn set_world_if_inside(chunk: &mut Chunk, x: i32, y: i32, z: i32, block: Block) {
    if !(0..CHUNK_HEIGHT as i32).contains(&y) {
        return;
    }
    let (origin_x, origin_z) = chunk.pos().world_origin();
    let local_x = x - origin_x;
    let local_z = z - origin_z;
    if (0..CHUNK_SIZE as i32).contains(&local_x) && (0..CHUNK_SIZE as i32).contains(&local_z) {
        let current = chunk.get(local_x as usize, y as usize, local_z as usize);
        if current == Block::Air || current == Block::Leaves {
            chunk.set(local_x as usize, y as usize, local_z as usize, block);
        }
    }
}

fn hash2(seed: u64, x: i32, z: i32) -> u64 {
    let mut value = seed
        ^ (x as i64 as u64).wrapping_mul(0x9E37_79B1_85EB_CA87)
        ^ (z as i64 as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
    value ^= value >> 30;
    value = value.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    value ^= value >> 27;
    value = value.wrapping_mul(0x94D0_49BB_1331_11EB);
    value ^ (value >> 31)
}

fn hash_unit(seed: u64, x: i32, z: i32) -> f64 {
    let bits = hash2(seed, x, z) >> 11;
    bits as f64 * (1.0 / ((1_u64 << 53) as f64)) * 2.0 - 1.0
}

fn fade(value: f64) -> f64 {
    value * value * value * (value * (value * 6.0 - 15.0) + 10.0)
}

fn lerp(a: f64, b: f64, amount: f64) -> f64 {
    a + (b - a) * amount
}

fn smoothstep(edge0: f64, edge1: f64, value: f64) -> f64 {
    let t = ((value - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
