use pumpkin_util::math::{block_box::BlockBox, lerp, vector3::Vector3};

use super::{
    chunk_noise_router::{ChunkNoiseFunctionComponent, MutableChunkNoiseFunctionComponentImpl},
    density_function::{
        NoiseFunctionComponentRange,
        beardifier::{Beardifier, BeardifierJunction, BeardifierStructure},
    },
    density_volume::{DensityBuffer, DensityVolume},
};

pub struct ChunkNoiseFunctionBuilderOptions {
    pub beardifier_structures: Vec<BeardifierStructure>,
    pub beardifier_junctions: Vec<BeardifierJunction>,
    pub affected_box: Option<BlockBox>,
}

impl ChunkNoiseFunctionBuilderOptions {
    #[must_use]
    pub const fn new(
        beardifier_structures: Vec<BeardifierStructure>,
        beardifier_junctions: Vec<BeardifierJunction>,
        affected_box: Option<BlockBox>,
    ) -> Self {
        Self {
            beardifier_structures,
            beardifier_junctions,
            affected_box,
        }
    }
}

pub struct Cache {
    pub(crate) input_index: usize,
    volume: Option<DensityVolume>,
    buffer: Option<DensityBuffer>,
    value_key: Option<Vector3<i32>>,
    value: f32,
    min_value: f32,
    max_value: f32,
}

impl Cache {
    #[must_use]
    pub const fn new(input_index: usize, min_value: f32, max_value: f32) -> Self {
        Self {
            input_index,
            volume: None,
            buffer: None,
            value_key: None,
            value: 0.0,
            min_value,
            max_value,
        }
    }
}

impl NoiseFunctionComponentRange for Cache {
    #[inline]
    fn min(&self) -> f32 {
        self.min_value
    }

    #[inline]
    fn max(&self) -> f32 {
        self.max_value
    }
}

impl MutableChunkNoiseFunctionComponentImpl for Cache {
    fn sample(
        &mut self,
        component_stack: &mut [ChunkNoiseFunctionComponent],
        pos: &Vector3<i32>,
    ) -> f32 {
        if self.value_key == Some(*pos) {
            return self.value;
        }
        if let (Some(volume), Some(buffer)) = (&self.volume, &self.buffer)
            && let Some(index) = volume.index_of_block(pos.x, pos.y, pos.z)
        {
            return buffer[index];
        }
        let value = ChunkNoiseFunctionComponent::sample_from_stack(
            &mut component_stack[..=self.input_index],
            pos,
        );
        self.value_key = Some(*pos);
        self.value = value;
        value
    }

    fn sample_volume(
        &mut self,
        component_stack: &mut [ChunkNoiseFunctionComponent],
        buffer: &mut [f32],
        volume: &DensityVolume,
    ) {
        if let (Some(cached_volume), Some(cached)) = (&self.volume, &self.buffer)
            && cached_volume.size_y > volume.size_y
            && *cached_volume
                == (DensityVolume {
                    size_y: cached_volume.size_y,
                    ..*volume
                })
        {
            for (column, cached) in buffer
                .chunks_exact_mut(volume.size_y)
                .zip(cached.chunks_exact(cached_volume.size_y))
            {
                column.copy_from_slice(&cached[..volume.size_y]);
            }
            return;
        }
        if self.volume.as_ref() != Some(volume) || self.buffer.is_none() {
            self.buffer = None;
            let mut cached = DensityBuffer::acquire(volume);
            ChunkNoiseFunctionComponent::sample_volume_from_stack(
                &mut component_stack[..=self.input_index],
                &mut cached,
                volume,
            );
            self.volume = Some(*volume);
            self.buffer = Some(cached);
        }
        if let Some(cached) = &self.buffer {
            buffer.copy_from_slice(cached);
        }
    }
}

pub struct Interpolated {
    pub(crate) input_index: usize,
    cell_size_xz: i32,
    cell_size_y: i32,
    cell_size_xz_inv: f32,
    cell_size_y_inv: f32,
    min_value: f32,
    max_value: f32,
}

impl Interpolated {
    #[must_use]
    pub const fn new(
        input_index: usize,
        cell_size_xz: i32,
        cell_size_y: i32,
        min_value: f32,
        max_value: f32,
    ) -> Self {
        Self {
            input_index,
            cell_size_xz,
            cell_size_y,
            cell_size_xz_inv: 1.0 / cell_size_xz as f32,
            cell_size_y_inv: 1.0 / cell_size_y as f32,
            min_value,
            max_value,
        }
    }

    const fn is_cell_aligned(&self, volume: &DensityVolume) -> bool {
        (volume.step_block_x == self.cell_size_xz || volume.size_x == 1)
            && (volume.step_block_y == self.cell_size_y || volume.size_y == 1)
            && (volume.step_block_z == self.cell_size_xz || volume.size_z == 1)
            && volume.min_block_x.rem_euclid(self.cell_size_xz) == 0
            && volume.min_block_y.rem_euclid(self.cell_size_y) == 0
            && volume.min_block_z.rem_euclid(self.cell_size_xz) == 0
    }

    pub(crate) fn cell_volume(&self, volume: &DensityVolume) -> DensityVolume {
        let min_cell_x = volume.min_block_x.div_euclid(self.cell_size_xz);
        let min_cell_y = volume.min_block_y.div_euclid(self.cell_size_y);
        let min_cell_z = volume.min_block_z.div_euclid(self.cell_size_xz);
        let corner_count = |min_cell: i32, max_block: i32, cell_size: i32| {
            (max_block.div_euclid(cell_size) - min_cell + 1) as usize
                + usize::from(max_block.rem_euclid(cell_size) != 0)
        };
        DensityVolume::new(
            corner_count(min_cell_x, volume.max_block_x(), self.cell_size_xz),
            corner_count(min_cell_y, volume.max_block_y(), self.cell_size_y),
            corner_count(min_cell_z, volume.max_block_z(), self.cell_size_xz),
            min_cell_x * self.cell_size_xz,
            min_cell_y * self.cell_size_y,
            min_cell_z * self.cell_size_xz,
            self.cell_size_xz,
            self.cell_size_y,
            self.cell_size_xz,
        )
    }

    fn sample_with_block_step(
        &self,
        component_stack: &mut [ChunkNoiseFunctionComponent],
        buffer: &mut [f32],
        volume: &DensityVolume,
    ) {
        let min_cell_x = volume.min_block_x.div_euclid(self.cell_size_xz);
        let min_cell_y = volume.min_block_y.div_euclid(self.cell_size_y);
        let min_cell_z = volume.min_block_z.div_euclid(self.cell_size_xz);
        let cell_count_y =
            (volume.max_block_y().div_euclid(self.cell_size_y) - min_cell_y + 1) as usize;
        let cell_volume = self.cell_volume(volume);
        let mut corners = DensityBuffer::acquire(&cell_volume);
        ChunkNoiseFunctionComponent::sample_volume_from_stack(
            &mut component_stack[..=self.input_index],
            &mut corners,
            &cell_volume,
        );

        let knot_count = cell_count_y + 1;
        let mut knots = DensityBuffer::with_len(knot_count);
        let skipped = volume.min_block_y.rem_euclid(self.cell_size_y) as usize;
        for (z, slab) in buffer
            .chunks_exact_mut(volume.size_x * volume.size_y)
            .enumerate()
        {
            let (cell_z, alpha_z) = self.locate(volume.block_z(z), min_cell_z);
            let next_z = (cell_z + 1).min(cell_volume.size_z - 1);
            for (x, column) in slab.chunks_exact_mut(volume.size_y).enumerate() {
                let (cell_x, alpha_x) = self.locate(volume.block_x(x), min_cell_x);
                let next_x = (cell_x + 1).min(cell_volume.size_x - 1);
                let corner_column = |x: usize, z: usize| {
                    let start = cell_volume.index_unchecked(x, 0, z);
                    &corners[start..start + cell_volume.size_y]
                };
                let near = corner_column(cell_x, cell_z)
                    .iter()
                    .zip(corner_column(cell_x, next_z));
                let far = corner_column(next_x, cell_z)
                    .iter()
                    .zip(corner_column(next_x, next_z));
                for (knot, ((v00, v01), (v10, v11))) in knots.iter_mut().zip(near.zip(far)) {
                    *knot = lerp(
                        alpha_x,
                        lerp(alpha_z, *v00, *v01),
                        lerp(alpha_z, *v10, *v11),
                    );
                }
                knots[knot_count - 1] = knots[cell_volume.size_y - 1];
                match self.cell_size_y {
                    2 => fill_column::<2>(column, &knots, self.cell_size_y_inv, skipped),
                    8 => fill_column::<8>(column, &knots, self.cell_size_y_inv, skipped),
                    height => fill_cells(
                        column,
                        &knots,
                        self.cell_size_y_inv,
                        height as usize,
                        skipped,
                    ),
                }
            }
        }
    }

    const fn locate(&self, block: i32, min_cell: i32) -> (usize, f32) {
        (
            (block.div_euclid(self.cell_size_xz) - min_cell) as usize,
            block.rem_euclid(self.cell_size_xz) as f32 * self.cell_size_xz_inv,
        )
    }
}

fn fill_cells(column: &mut [f32], knots: &[f32], height_inv: f32, height: usize, skipped: usize) {
    let mut rest = column;
    let mut skipped = skipped;
    for pair in knots.windows(2) {
        let (cell, above) = rest.split_at_mut(rest.len().min(height - skipped));
        let step = (pair[1] - pair[0]) * height_inv;
        let mut value = pair[0] + step * skipped as f32;
        for slot in cell {
            *slot = value;
            value += step;
        }
        rest = above;
        skipped = 0;
    }
}

const CELL_LANES: usize = 8;

fn fill_column<const HEIGHT: usize>(
    column: &mut [f32],
    knots: &[f32],
    height_inv: f32,
    skipped: usize,
) {
    let (first, column) = column.split_at_mut(((HEIGHT - skipped) % HEIGHT).min(column.len()));
    let first_cells = usize::from(skipped > 0);
    fill_cells(first, &knots[..=first_cells], height_inv, HEIGHT, skipped);
    let knots = &knots[first_cells..];
    let group = HEIGHT * CELL_LANES;
    let groups = column.len() / group;
    for (cells, ends) in column
        .chunks_exact_mut(group)
        .zip(knots.windows(CELL_LANES + 1).step_by(CELL_LANES))
    {
        let steps: [f32; CELL_LANES] =
            std::array::from_fn(|lane| (ends[lane + 1] - ends[lane]) * height_inv);
        let mut values: [f32; CELL_LANES] =
            std::array::from_fn(|lane| ends[lane] + steps[lane] * 0.0);
        let mut rows = [[0.0; CELL_LANES]; HEIGHT];
        for row in &mut rows {
            *row = values;
            for lane in 0..CELL_LANES {
                values[lane] += steps[lane];
            }
        }
        for (lane, cell) in cells.as_chunks_mut::<HEIGHT>().0.iter_mut().enumerate() {
            for (slot, row) in cell.iter_mut().zip(&rows) {
                *slot = row[lane];
            }
        }
    }
    fill_cells(
        &mut column[groups * group..],
        &knots[groups * CELL_LANES..],
        height_inv,
        HEIGHT,
        0,
    );
}

impl NoiseFunctionComponentRange for Interpolated {
    #[inline]
    fn min(&self) -> f32 {
        self.min_value
    }

    #[inline]
    fn max(&self) -> f32 {
        self.max_value
    }
}

impl MutableChunkNoiseFunctionComponentImpl for Interpolated {
    fn sample(
        &mut self,
        component_stack: &mut [ChunkNoiseFunctionComponent],
        pos: &Vector3<i32>,
    ) -> f32 {
        let x_in_cell = pos.x.rem_euclid(self.cell_size_xz);
        let y_in_cell = pos.y.rem_euclid(self.cell_size_y);
        let z_in_cell = pos.z.rem_euclid(self.cell_size_xz);
        if x_in_cell == 0 && y_in_cell == 0 && z_in_cell == 0 {
            return ChunkNoiseFunctionComponent::sample_from_stack(
                &mut component_stack[..=self.input_index],
                pos,
            );
        }
        let cell_volume = DensityVolume::new(
            2,
            2,
            2,
            pos.x - x_in_cell,
            pos.y - y_in_cell,
            pos.z - z_in_cell,
            self.cell_size_xz,
            self.cell_size_y,
            self.cell_size_xz,
        );
        let mut corners = DensityBuffer::acquire(&cell_volume);
        ChunkNoiseFunctionComponent::sample_volume_from_stack(
            &mut component_stack[..=self.input_index],
            &mut corners,
            &cell_volume,
        );
        let corner = |x: usize, y: usize, z: usize| corners[cell_volume.index_unchecked(x, y, z)];
        let delta_x = x_in_cell as f32 / self.cell_size_xz as f32;
        let delta_y = y_in_cell as f32 / self.cell_size_y as f32;
        let delta_z = z_in_cell as f32 / self.cell_size_xz as f32;
        lerp(
            delta_z,
            lerp(
                delta_y,
                lerp(delta_x, corner(0, 0, 0), corner(1, 0, 0)),
                lerp(delta_x, corner(0, 1, 0), corner(1, 1, 0)),
            ),
            lerp(
                delta_y,
                lerp(delta_x, corner(0, 0, 1), corner(1, 0, 1)),
                lerp(delta_x, corner(0, 1, 1), corner(1, 1, 1)),
            ),
        )
    }

    fn sample_volume(
        &mut self,
        component_stack: &mut [ChunkNoiseFunctionComponent],
        buffer: &mut [f32],
        volume: &DensityVolume,
    ) {
        if self.is_cell_aligned(volume) {
            ChunkNoiseFunctionComponent::sample_volume_from_stack(
                &mut component_stack[..=self.input_index],
                buffer,
                volume,
            );
        } else if volume.is_block_step() {
            self.sample_with_block_step(component_stack, buffer, volume);
        } else {
            let block_volume = DensityVolume::with_block_step(
                volume.size_x * volume.step_block_x as usize,
                volume.size_y * volume.step_block_y as usize,
                volume.size_z * volume.step_block_z as usize,
                volume.min_block_x,
                volume.min_block_y,
                volume.min_block_z,
            );
            let mut blocks = DensityBuffer::acquire(&block_volume);
            self.sample_with_block_step(component_stack, &mut blocks, &block_volume);
            for z in 0..volume.size_z {
                for x in 0..volume.size_x {
                    for y in 0..volume.size_y {
                        buffer[volume.index_unchecked(x, y, z)] = blocks[block_volume
                            .index_unchecked(
                                x * volume.step_block_x as usize,
                                y * volume.step_block_y as usize,
                                z * volume.step_block_z as usize,
                            )];
                    }
                }
            }
        }
    }
}

pub enum ChunkSpecificNoiseFunctionComponent {
    Cache(Cache),
    Interpolated(Interpolated),
    Beardifier(Beardifier),
}

impl NoiseFunctionComponentRange for ChunkSpecificNoiseFunctionComponent {
    #[inline]
    fn min(&self) -> f32 {
        match self {
            Self::Cache(c) => c.min(),
            Self::Interpolated(i) => i.min(),
            Self::Beardifier(b) => b.min(),
        }
    }

    #[inline]
    fn max(&self) -> f32 {
        match self {
            Self::Cache(c) => c.max(),
            Self::Interpolated(i) => i.max(),
            Self::Beardifier(b) => b.max(),
        }
    }
}

impl MutableChunkNoiseFunctionComponentImpl for ChunkSpecificNoiseFunctionComponent {
    #[inline]
    fn sample(
        &mut self,
        component_stack: &mut [ChunkNoiseFunctionComponent],
        pos: &Vector3<i32>,
    ) -> f32 {
        match self {
            Self::Cache(c) => c.sample(component_stack, pos),
            Self::Interpolated(i) => i.sample(component_stack, pos),
            Self::Beardifier(b) => b.sample(component_stack, pos),
        }
    }

    #[inline]
    fn sample_volume(
        &mut self,
        component_stack: &mut [ChunkNoiseFunctionComponent],
        buffer: &mut [f32],
        volume: &DensityVolume,
    ) {
        match self {
            Self::Cache(c) => c.sample_volume(component_stack, buffer, volume),
            Self::Interpolated(i) => i.sample_volume(component_stack, buffer, volume),
            Self::Beardifier(b) => b.sample_volume(component_stack, buffer, volume),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pumpkin_util::random::{RandomImpl, xoroshiro128::Xoroshiro};

    fn check<const HEIGHT: usize>(random: &mut Xoroshiro) {
        let height_inv = 1.0 / HEIGHT as f32;
        for skipped in 0..HEIGHT {
            for len in [1, HEIGHT * 2 - skipped, 112, 384] {
                let cells = (skipped + len).div_ceil(HEIGHT);
                let knots: Vec<f32> = (0..=cells).map(|_| random.next_f32() - 0.5).collect();
                let mut vector = vec![f32::NAN; len];
                fill_column::<HEIGHT>(&mut vector, &knots, height_inv, skipped);
                let mut scalar = vec![f32::NAN; len];
                fill_cells(&mut scalar, &knots, height_inv, HEIGHT, skipped);
                assert_eq!(
                    vector.iter().map(|v| v.to_bits()).collect::<Vec<_>>(),
                    scalar.iter().map(|v| v.to_bits()).collect::<Vec<_>>(),
                    "{HEIGHT}-high cells, {len} blocks from {skipped}"
                );
                assert_eq!(
                    vector[0],
                    knots[0] + (knots[1] - knots[0]) * height_inv * skipped as f32
                );
            }
        }
    }

    #[test]
    fn grouped_cells_fill_a_column_like_single_cells() {
        let mut random = Xoroshiro::from_seed(11);
        check::<2>(&mut random);
        check::<8>(&mut random);
    }
}
