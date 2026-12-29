use bytemuck::{Pod, Zeroable};
use rayon::prelude::*;

pub const CHUNK_SIZE: usize = 16;
pub const CHUNK_VOLUME: usize = CHUNK_SIZE * CHUNK_SIZE * CHUNK_SIZE;

#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum BlockType {
    Air = 0,
    Grass = 1,
    Dirt = 2,
    Stone = 3,
    OakLog = 4,
    OakLeaves = 5,
}

impl BlockType {
    #[inline]
    pub fn is_solid(self) -> bool {
        self != BlockType::Air
    }

    /// Returns tile index inside the 4x2 procedural texture atlas for a given face.
    /// Atlas layout (4 columns x 2 rows):
    /// 0: Grass Top, 1: Grass Side, 2: Dirt, 3: Stone,
    /// 4: Oak Log Side, 5: Oak Log Top, 6: Oak Leaves
    #[inline]
    pub fn atlas_tile(self, face: Face) -> u32 {
        match self {
            BlockType::Air => 0,
            BlockType::Grass => match face {
                Face::PosY => 0,
                Face::NegY => 2,
                _ => 1,
            },
            BlockType::Dirt => 2,
            BlockType::Stone => 3,
            BlockType::OakLog => match face {
                Face::PosY | Face::NegY => 5,
                _ => 4,
            },
            BlockType::OakLeaves => 6,
        }
    }
}

#[derive(Copy, Clone, Debug)]
pub enum Face {
    PosY,
    NegY,
    PosX,
    NegX,
    PosZ,
    NegZ,
}

impl Face {
    pub const ALL: [Face; 6] = [
        Face::PosY,
        Face::NegY,
        Face::PosX,
        Face::NegX,
        Face::PosZ,
        Face::NegZ,
    ];

    #[inline]
    pub fn offset(self) -> (isize, isize, isize) {
        match self {
            Face::PosY => (0, 1, 0),
            Face::NegY => (0, -1, 0),
            Face::PosX => (1, 0, 0),
            Face::NegX => (-1, 0, 0),
            Face::PosZ => (0, 0, 1),
            Face::NegZ => (0, 0, -1),
        }
    }

    #[inline]
    pub fn shade(self) -> f32 {
        match self {
            Face::PosY => 1.0,
            Face::PosZ | Face::NegZ => 0.85,
            Face::PosX | Face::NegX => 0.72,
            Face::NegY => 0.55,
        }
    }
}

#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct VoxelVertex {
    pub position: [f32; 3],
    pub uv: [f32; 2],
    pub shade: f32,
}

impl VoxelVertex {
    pub const ATTRIBS: [wgpu::VertexAttribute; 3] = wgpu::vertex_attr_array![
        0 => Float32x3,
        1 => Float32x2,
        2 => Float32,
    ];

    pub fn desc() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<VoxelVertex>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &Self::ATTRIBS,
        }
    }
}

/// Compact palette-based chunk storage (1 byte per voxel index in Phase 1).
pub struct Chunk {
    palette: Vec<BlockType>,
    indices: Vec<u8>,
}

impl Chunk {
    pub fn new_demo_island() -> Self {
        let mut chunk = Self {
            palette: vec![BlockType::Air],
            indices: vec![0; CHUNK_VOLUME],
        };

        // Sculpt a small Minecraft-style terraced island with a tree
        for x in 0..CHUNK_SIZE {
            for z in 0..CHUNK_SIZE {
                let dx = x as f32 - 7.5;
                let dz = z as f32 - 7.5;
                let dist = (dx * dx + dz * dz).sqrt();
                let height = (7.5 - dist * 0.45).round().clamp(2.0, 7.0) as usize;

                for y in 0..=height {
                    let block = if y == height {
                        BlockType::Grass
                    } else if y + 2 >= height {
                        BlockType::Dirt
                    } else {
                        BlockType::Stone
                    };
                    chunk.set_block(x, y, z, block);
                }
            }
        }

        // Oak tree trunk at center (8, 8..=12, 8)
        for y in 8..=12 {
            chunk.set_block(8, y, 8, BlockType::OakLog);
        }

        // Oak leaves canopy
        for lx in 6..=10 {
            for lz in 6..=10 {
                for ly in 11..=13 {
                    let is_corner = (lx == 6 || lx == 10) && (lz == 6 || lz == 10);
                    if ly == 13 && (lx == 6 || lx == 10 || lz == 6 || lz == 10) {
                        continue;
                    }
                    if !(is_corner && ly >= 12) && chunk.get_block(lx, ly, lz) == BlockType::Air {
                        chunk.set_block(lx, ly, lz, BlockType::OakLeaves);
                    }
                }
            }
        }

        chunk
    }

    #[inline]
    fn idx(x: usize, y: usize, z: usize) -> usize {
        (y * CHUNK_SIZE + z) * CHUNK_SIZE + x
    }

    pub fn set_block(&mut self, x: usize, y: usize, z: usize, block: BlockType) {
        if x >= CHUNK_SIZE || y >= CHUNK_SIZE || z >= CHUNK_SIZE {
            return;
        }
        let palette_idx = match self.palette.iter().position(|&b| b == block) {
            Some(i) => i as u8,
            None => {
                self.palette.push(block);
                (self.palette.len() - 1) as u8
            }
        };
        self.indices[Self::idx(x, y, z)] = palette_idx;
    }

    #[inline]
    pub fn get_block(&self, x: usize, y: usize, z: usize) -> BlockType {
        let p_idx = self.indices[Self::idx(x, y, z)] as usize;
        self.palette[p_idx]
    }

    #[inline]
    fn is_neighbor_solid(&self, x: isize, y: isize, z: isize) -> bool {
        if x < 0
            || y < 0
            || z < 0
            || x >= CHUNK_SIZE as isize
            || y >= CHUNK_SIZE as isize
            || z >= CHUNK_SIZE as isize
        {
            return false;
        }
        self.get_block(x as usize, y as usize, z as usize).is_solid()
    }

    /// Parallel multi-core chunk meshing using Rayon (1 task per Y layer).
    pub fn build_mesh(&self) -> (Vec<VoxelVertex>, Vec<u32>) {
        let layer_meshes: Vec<(Vec<VoxelVertex>, Vec<u32>)> = (0..CHUNK_SIZE)
            .into_par_iter()
            .map(|y| {
                let mut verts = Vec::with_capacity(512);
                let mut inds = Vec::with_capacity(768);

                for z in 0..CHUNK_SIZE {
                    for x in 0..CHUNK_SIZE {
                        let block = self.get_block(x, y, z);
                        if !block.is_solid() {
                            continue;
                        }

                        for face in Face::ALL {
                            let (ox, oy, oz) = face.offset();
                            if self.is_neighbor_solid(
                                x as isize + ox,
                                y as isize + oy,
                                z as isize + oz,
                            ) {
                                continue;
                            }
                            emit_face(&mut verts, &mut inds, x as f32, y as f32, z as f32, face, block);
                        }
                    }
                }
                (verts, inds)
            })
            .collect();

        let total_verts: usize = layer_meshes.iter().map(|(v, _)| v.len()).sum();
        let total_inds: usize = layer_meshes.iter().map(|(_, i)| i.len()).sum();

        let mut vertices = Vec::with_capacity(total_verts);
        let mut indices = Vec::with_capacity(total_inds);

        for (layer_v, layer_i) in layer_meshes {
            let base = vertices.len() as u32;
            vertices.extend_from_slice(&layer_v);
            indices.extend(layer_i.into_iter().map(|idx| idx + base));
        }

        (vertices, indices)
    }
}

fn emit_face(
    verts: &mut Vec<VoxelVertex>,
    inds: &mut Vec<u32>,
    x: f32,
    y: f32,
    z: f32,
    face: Face,
    block: BlockType,
) {
    const ATLAS_COLS: f32 = 4.0;
    const ATLAS_ROWS: f32 = 2.0;
    let tile = block.atlas_tile(face);
    let col = (tile % 4) as f32;
    let row = (tile / 4) as f32;

    // Tiny inset prevents texture bleeding on mobile GPUs
    let eps = 0.002;
    let u0 = col / ATLAS_COLS + eps;
    let u1 = (col + 1.0) / ATLAS_COLS - eps;
    let v0 = row / ATLAS_ROWS + eps;
    let v1 = (row + 1.0) / ATLAS_ROWS - eps;

    let shade = face.shade();
    let base = verts.len() as u32;

    // Counter-clockwise winding when viewed from outside each face
    let positions: [[f32; 3]; 4] = match face {
        Face::PosY => [
            [x, y + 1.0, z],
            [x, y + 1.0, z + 1.0],
            [x + 1.0, y + 1.0, z + 1.0],
            [x + 1.0, y + 1.0, z],
        ],
        Face::NegY => [
            [x, y, z],
            [x + 1.0, y, z],
            [x + 1.0, y, z + 1.0],
            [x, y, z + 1.0],
        ],
        Face::PosX => [
            [x + 1.0, y, z + 1.0],
            [x + 1.0, y, z],
            [x + 1.0, y + 1.0, z],
            [x + 1.0, y + 1.0, z + 1.0],
        ],
        Face::NegX => [
            [x, y, z],
            [x, y, z + 1.0],
            [x, y + 1.0, z + 1.0],
            [x, y + 1.0, z],
        ],
        Face::PosZ => [
            [x, y, z + 1.0],
            [x + 1.0, y, z + 1.0],
            [x + 1.0, y + 1.0, z + 1.0],
            [x, y + 1.0, z + 1.0],
        ],
        Face::NegZ => [
            [x + 1.0, y, z],
            [x, y, z],
            [x, y + 1.0, z],
            [x + 1.0, y + 1.0, z],
        ],
    };

    let uvs: [[f32; 2]; 4] = match face {
        Face::PosY | Face::NegY => [[u0, v0], [u0, v1], [u1, v1], [u1, v0]],
        _ => [[u0, v1], [u1, v1], [u1, v0], [u0, v0]],
    };

    for i in 0..4 {
        verts.push(VoxelVertex {
            position: positions[i],
            uv: uvs[i],
            shade,
        });
    }

    inds.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
}
