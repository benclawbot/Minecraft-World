use crate::{block::Block, chunk::BlockPos};
use anyhow::{Context, Result, bail};
use ron::ser::PrettyConfig;
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
};

pub const SAVE_VERSION: u32 = 1;
const MAX_SAVE_BYTES: u64 = 128 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SaveData {
    pub version: u32,
    pub seed: u64,
    pub player_position: [f32; 3],
    pub yaw: f32,
    pub pitch: f32,
    pub time_of_day: f32,
    pub selected_block: Block,
    pub overrides: HashMap<BlockPos, Block>,
}

impl SaveData {
    pub fn new(seed: u64) -> Self {
        Self {
            version: SAVE_VERSION,
            seed,
            player_position: [8.0, 82.0, 8.0],
            yaw: -90.0_f32.to_radians(),
            pitch: -15.0_f32.to_radians(),
            time_of_day: 0.28,
            selected_block: Block::Stone,
            overrides: HashMap::new(),
        }
    }
}

pub fn save_world_atomic(path: impl AsRef<Path>, data: &SaveData) -> Result<()> {
    validate(data)?;
    let path = path.as_ref();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("create save directory {}", parent.display()))?;
    }
    let temporary = temporary_path(path);
    let serialized =
        ron::ser::to_string_pretty(data, PrettyConfig::new()).context("serialize world save")?;
    fs::write(&temporary, serialized)
        .with_context(|| format!("write temporary save {}", temporary.display()))?;
    fs::rename(&temporary, path).with_context(|| format!("replace save {}", path.display()))?;
    Ok(())
}

pub fn load_world(path: impl AsRef<Path>) -> Result<SaveData> {
    let path = path.as_ref();
    let metadata =
        fs::metadata(path).with_context(|| format!("inspect world save {}", path.display()))?;
    if metadata.len() > MAX_SAVE_BYTES {
        bail!(
            "world save is {} bytes; maximum accepted size is {} bytes",
            metadata.len(),
            MAX_SAVE_BYTES
        );
    }
    let text =
        fs::read_to_string(path).with_context(|| format!("read world save {}", path.display()))?;
    let data: SaveData = ron::from_str(&text).context("parse world save")?;
    validate(&data)?;
    Ok(data)
}

fn validate(data: &SaveData) -> Result<()> {
    if data.version != SAVE_VERSION {
        bail!(
            "unsupported save version {}, expected {}",
            data.version,
            SAVE_VERSION
        );
    }
    if !data.player_position.iter().all(|value| value.is_finite())
        || !data.yaw.is_finite()
        || !data.pitch.is_finite()
        || !data.time_of_day.is_finite()
    {
        bail!("save contains non-finite player or time values");
    }
    if data
        .overrides
        .keys()
        .any(|pos| !(0..crate::chunk::CHUNK_HEIGHT as i32).contains(&pos.y))
    {
        bail!("save contains an out-of-bounds block override");
    }
    Ok(())
}

fn temporary_path(path: &Path) -> PathBuf {
    let mut extension = path
        .extension()
        .map(|value| value.to_os_string())
        .unwrap_or_default();
    extension.push(".tmp");
    path.with_extension(extension)
}
