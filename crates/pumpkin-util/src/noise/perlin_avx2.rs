use std::arch::x86_64::{
    __m256, __m256i, _mm256_add_epi32, _mm256_add_ps, _mm256_and_si256, _mm256_castsi256_ps,
    _mm256_i32gather_epi32, _mm256_loadu_ps, _mm256_loadu_si256, _mm256_mul_ps, _mm256_or_si256,
    _mm256_set1_epi32, _mm256_set1_ps, _mm256_setr_epi8, _mm256_setzero_ps, _mm256_setzero_si256,
    _mm256_shuffle_epi8, _mm256_srli_epi32, _mm256_storeu_ps, _mm256_sub_ps,
};

#[cfg(not(target_feature = "avx2"))]
compile_error!("the noise kernels need AVX2; build with the repository's .cargo/config.toml");

pub const LANES: usize = 8;
pub const BLOCK: usize = 64;
const GROUPS: usize = BLOCK / LANES;
pub const PERMUTATION_PAD: usize = 3;
pub type Permutations = [u8; 256 + PERMUTATION_PAD];

pub struct HeightTerms {
    pub len: usize,
    pub floor: [i32; BLOCK],
    pub relative: [f32; BLOCK],
    pub alpha: [f32; BLOCK],
}

impl HeightTerms {
    pub const fn new() -> Self {
        Self {
            len: 0,
            floor: [0; BLOCK],
            relative: [0.0; BLOCK],
            alpha: [0.0; BLOCK],
        }
    }

    fn repeats(&self, group: usize) -> bool {
        let start = group * LANES;
        group > 0 && self.floor[start - LANES..start] == self.floor[start..start + LANES]
    }
}

pub struct AxisTerms {
    pub floor: i32,
    pub relative: f32,
    pub alpha: f32,
}

struct RowHashes {
    corners: [[__m256i; 4]; GROUPS],
}

struct ColumnCorners {
    flat: [__m256; 8],
    slope: [__m256; 8],
}

#[expect(
    clippy::undocumented_unsafe_blocks,
    reason = "the array reference covers the eight lanes read"
)]
#[target_feature(enable = "avx2")]
#[inline]
fn load_i32(values: &[i32; LANES]) -> __m256i {
    unsafe { _mm256_loadu_si256(values.as_ptr().cast()) }
}

#[expect(
    clippy::undocumented_unsafe_blocks,
    reason = "the array reference covers the eight lanes read"
)]
#[target_feature(enable = "avx2")]
#[inline]
fn load_f32(values: &[f32; LANES]) -> __m256 {
    unsafe { _mm256_loadu_ps(values.as_ptr()) }
}

#[expect(
    clippy::undocumented_unsafe_blocks,
    reason = "the array reference covers the eight lanes written"
)]
#[target_feature(enable = "avx2")]
#[inline]
fn store_f32(values: &mut [f32; LANES], lanes: __m256) {
    unsafe { _mm256_storeu_ps(values.as_mut_ptr(), lanes) }
}

#[expect(
    clippy::undocumented_unsafe_blocks,
    reason = "indices are masked to 0..=255 and four bytes from there stay inside the padded table"
)]
#[target_feature(enable = "avx2")]
#[inline]
fn permute_to_top_byte(permutations: &Permutations, index: __m256i) -> __m256i {
    let index = _mm256_and_si256(index, _mm256_set1_epi32(0xFF));
    unsafe { _mm256_i32gather_epi32::<1>(permutations.as_ptr().cast(), index) }
}

#[target_feature(enable = "avx2")]
#[inline]
fn permute(permutations: &Permutations, index: __m256i) -> __m256i {
    _mm256_srli_epi32::<24>(permute_to_top_byte(permutations, index))
}

macro_rules! doubled_gradients {
    ($($component:literal),*) => {
        _mm256_setr_epi8($(doubled_top_byte($component)),*, $(doubled_top_byte($component)),*)
    };
}

const fn doubled_top_byte(component: i8) -> i8 {
    match component {
        0 => 0,
        1 => 0x40,
        _ => 0xC0u8 as i8,
    }
}

#[target_feature(enable = "avx2")]
#[inline]
fn doubled_gradient(permutations: &Permutations, index: __m256i) -> [__m256; 3] {
    let hash = _mm256_or_si256(
        _mm256_and_si256(
            permute_to_top_byte(permutations, index),
            _mm256_set1_epi32(0x0F00_0000),
        ),
        _mm256_set1_epi32(0x0080_8080),
    );
    let x = doubled_gradients!(1, -1, 1, -1, 1, -1, 1, -1, 0, 0, 0, 0, 1, 0, -1, 0);
    let y = doubled_gradients!(1, 1, -1, -1, 0, 0, 0, 0, 1, -1, 1, -1, 1, -1, 1, -1);
    let z = doubled_gradients!(0, 0, 0, 0, 1, 1, -1, -1, 1, 1, -1, -1, 0, 1, 0, -1);
    [
        _mm256_castsi256_ps(_mm256_shuffle_epi8(x, hash)),
        _mm256_castsi256_ps(_mm256_shuffle_epi8(y, hash)),
        _mm256_castsi256_ps(_mm256_shuffle_epi8(z, hash)),
    ]
}

#[target_feature(enable = "avx2")]
#[inline]
fn lerp(delta: __m256, start: __m256, end: __m256) -> __m256 {
    _mm256_add_ps(start, _mm256_mul_ps(delta, _mm256_sub_ps(end, start)))
}

impl RowHashes {
    #[target_feature(enable = "avx2")]
    fn new(permutations: &Permutations, x: &AxisTerms, heights: &HeightTerms) -> Self {
        let hash = |x: i32| {
            _mm256_set1_epi32(i32::from(
                permutations[(x & 0xFF) as usize + PERMUTATION_PAD],
            ))
        };
        let [x0, x1] = [hash(x.floor), hash(x.floor + 1)];
        let mut corners = [[_mm256_setzero_si256(); 4]; GROUPS];
        let one = _mm256_set1_epi32(1);
        let (floors, _) = heights.floor.as_chunks::<LANES>();
        for (corner, floor) in corners
            .iter_mut()
            .zip(floors)
            .take(heights.len.div_ceil(LANES))
        {
            let low_x = _mm256_add_epi32(x0, load_i32(floor));
            let high_x = _mm256_add_epi32(x1, load_i32(floor));
            *corner = [
                permute(permutations, low_x),
                permute(permutations, high_x),
                permute(permutations, _mm256_add_epi32(low_x, one)),
                permute(permutations, _mm256_add_epi32(high_x, one)),
            ];
        }
        Self { corners }
    }
}

impl ColumnCorners {
    #[target_feature(enable = "avx2")]
    #[inline]
    fn new(
        permutations: &Permutations,
        hashes: &[__m256i; 4],
        x: &AxisTerms,
        z: &AxisTerms,
    ) -> Self {
        let relative_x = [_mm256_set1_ps(x.relative), _mm256_set1_ps(x.relative - 1.0)];
        let relative_z = [_mm256_set1_ps(z.relative), _mm256_set1_ps(z.relative - 1.0)];
        let floor_z = [_mm256_set1_epi32(z.floor), _mm256_set1_epi32(z.floor + 1)];
        let mut flat = [_mm256_setzero_ps(); 8];
        let mut slope = [_mm256_setzero_ps(); 8];
        for corner in 0..8 {
            let side_z = corner >> 2;
            let index = _mm256_add_epi32(hashes[corner & 3], floor_z[side_z]);
            let [gradient_x, gradient_y, gradient_z] = doubled_gradient(permutations, index);
            flat[corner] = _mm256_add_ps(
                _mm256_mul_ps(gradient_x, relative_x[corner & 1]),
                _mm256_mul_ps(gradient_z, relative_z[side_z]),
            );
            slope[corner] = gradient_y;
        }
        Self { flat, slope }
    }

    #[target_feature(enable = "avx2")]
    #[inline]
    fn sample(&self, alpha: [__m256; 3], relative_y: __m256) -> __m256 {
        let above = _mm256_sub_ps(relative_y, _mm256_set1_ps(1.0));
        let dot = |corner: usize, relative: __m256| {
            _mm256_add_ps(
                self.flat[corner],
                _mm256_mul_ps(self.slope[corner], relative),
            )
        };
        let edge = |first: usize, relative: __m256| {
            lerp(alpha[0], dot(first, relative), dot(first + 1, relative))
        };
        lerp(
            alpha[2],
            lerp(alpha[1], edge(0, relative_y), edge(2, above)),
            lerp(alpha[1], edge(4, relative_y), edge(6, above)),
        )
    }
}

#[expect(
    clippy::undocumented_unsafe_blocks,
    reason = "this file refuses to compile without AVX2"
)]
pub fn add_columns(
    permutations: &Permutations,
    out: &mut [f32],
    stride: usize,
    axes: [&[AxisTerms]; 2],
    heights: &HeightTerms,
    amplitude: f32,
) {
    unsafe { add_block(permutations, out, stride, axes, heights, amplitude) }
}

#[target_feature(enable = "avx2")]
fn add_block(
    permutations: &Permutations,
    out: &mut [f32],
    stride: usize,
    [xs, zs]: [&[AxisTerms]; 2],
    heights: &HeightTerms,
    amplitude: f32,
) {
    for (index_x, x) in xs.iter().enumerate() {
        let row = RowHashes::new(permutations, x, heights);
        for (index_z, z) in zs.iter().enumerate() {
            let first = (index_z * xs.len() + index_x) * stride;
            let column = &mut out[first..first + heights.len];
            add_column(permutations, column, &row, [x, z], heights, amplitude);
        }
    }
}

#[target_feature(enable = "avx2")]
#[inline]
fn add_column(
    permutations: &Permutations,
    out: &mut [f32],
    row: &RowHashes,
    [x, z]: [&AxisTerms; 2],
    heights: &HeightTerms,
    amplitude: f32,
) {
    let half_amplitude = _mm256_set1_ps(amplitude * 0.5);
    let alpha_x = _mm256_set1_ps(x.alpha);
    let alpha_z = _mm256_set1_ps(z.alpha);
    let (relatives, _) = heights.relative.as_chunks::<LANES>();
    let (alphas, _) = heights.alpha.as_chunks::<LANES>();
    let mut corners = ColumnCorners {
        flat: [_mm256_setzero_ps(); 8],
        slope: [_mm256_setzero_ps(); 8],
    };
    for (group, lanes) in out.chunks_mut(LANES).enumerate() {
        if !heights.repeats(group) {
            corners = ColumnCorners::new(permutations, &row.corners[group], x, z);
        }
        let value = corners.sample(
            [alpha_x, load_f32(&alphas[group]), alpha_z],
            load_f32(&relatives[group]),
        );
        let value = _mm256_mul_ps(half_amplitude, value);
        if let Ok(full) = <&mut [f32; LANES]>::try_from(&mut *lanes) {
            store_f32(full, _mm256_add_ps(load_f32(full), value));
        } else {
            let mut partial = [0.0; LANES];
            partial[..lanes.len()].copy_from_slice(lanes);
            let sum = _mm256_add_ps(load_f32(&partial), value);
            store_f32(&mut partial, sum);
            lanes.copy_from_slice(&partial[..lanes.len()]);
        }
    }
}
