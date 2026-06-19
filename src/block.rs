use serde::{Deserialize, Serialize};

#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Block {
    #[default]
    Air = 0,
    Stone = 1,
    Dirt = 2,
    Grass = 3,
    Sand = 4,
    Snow = 5,
    Water = 6,
    Wood = 7,
    Leaves = 8,
    Torch = 9,
}

impl Block {
    pub const PLACEABLE: [Self; 8] = [
        Self::Stone,
        Self::Dirt,
        Self::Grass,
        Self::Sand,
        Self::Snow,
        Self::Wood,
        Self::Leaves,
        Self::Torch,
    ];

    pub const fn is_rendered(self) -> bool {
        !matches!(self, Self::Air)
    }

    pub const fn is_transparent(self) -> bool {
        matches!(self, Self::Air | Self::Water | Self::Leaves | Self::Torch)
    }

    pub const fn is_fluid(self) -> bool {
        matches!(self, Self::Water)
    }

    pub const fn is_wind_animated(self) -> bool {
        matches!(self, Self::Grass | Self::Leaves)
    }

    pub const fn is_emissive(self) -> bool {
        matches!(self, Self::Torch)
    }

    pub const fn material_id(self) -> u32 {
        self as u32
    }
}
