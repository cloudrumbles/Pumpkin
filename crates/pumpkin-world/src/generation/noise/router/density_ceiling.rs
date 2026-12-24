use pumpkin_data::noise_router::{BinaryOperation, LinearOperation, Tiling, UnaryOperation};

use super::{
    chunk_density_function::{ChunkSpecificNoiseFunctionComponent, Interpolated},
    chunk_noise_router::ChunkNoiseFunctionComponent,
    density_function::{NoiseFunctionComponentRange, misc::Gradient},
    density_volume::{DensityBuffer, DensityVolume},
    proto_noise_router::{
        DependentProtoNoiseFunctionComponent, IndependentProtoNoiseFunctionComponent,
    },
};

const ROUNDING_MARGIN: f32 = 1e-3;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Bounds {
    min: f32,
    max: f32,
}

impl Bounds {
    fn of(component: &impl NoiseFunctionComponentRange) -> Self {
        Self {
            min: component.min(),
            max: component.max(),
        }
    }

    const fn exactly(value: f32) -> Self {
        Self {
            min: value,
            max: value,
        }
    }

    fn of_values(values: impl IntoIterator<Item = f32>) -> Self {
        values.into_iter().fold(
            Self {
                min: f32::INFINITY,
                max: f32::NEG_INFINITY,
            },
            |bounds, value| {
                if value.is_nan() {
                    Self::UNKNOWN
                } else {
                    Self {
                        min: bounds.min.min(value),
                        max: bounds.max.max(value),
                    }
                }
            },
        )
    }

    const UNKNOWN: Self = Self {
        min: f32::NEG_INFINITY,
        max: f32::INFINITY,
    };

    const fn hull(self, other: Self) -> Self {
        Self {
            min: self.min.min(other.min),
            max: self.max.max(other.max),
        }
    }

    fn through(self, monotone: impl Fn(f32) -> f32) -> Self {
        Self::of_values([monotone(self.min), monotone(self.max)])
    }

    fn times(self, other: Self) -> Self {
        let products = [
            self.min * other.min,
            self.min * other.max,
            self.max * other.min,
            self.max * other.max,
        ];
        if products.iter().any(|product| product.is_nan()) {
            Self::UNKNOWN
        } else {
            Self::of_values(products)
        }
    }

    fn magnitude(self) -> Self {
        if self.min <= 0.0 && self.max >= 0.0 {
            Self {
                min: 0.0,
                max: self.max.max(-self.min),
            }
        } else {
            self.through(f32::abs)
        }
    }
}

struct Terrain {
    interpolated: usize,
    cache: usize,
    levels: Vec<Bounds>,
}

struct Slab<'a> {
    volume: &'a DensityVolume,
    terrain: &'a Terrain,
    cell: usize,
    min_y: i32,
    max_y: i32,
}

pub fn density_ceiling(
    stack: &mut [ChunkNoiseFunctionComponent],
    root: usize,
    volume: &DensityVolume,
) -> i32 {
    let top = volume.min_block_y + volume.size_y as i32;
    let Some((interpolated, cells)) = first(stack, root, &|component| match component {
        ChunkNoiseFunctionComponent::Chunk(ChunkSpecificNoiseFunctionComponent::Interpolated(
            interpolated,
        )) => Some(interpolated.cell_volume(volume)),
        _ => None,
    }) else {
        return top;
    };
    let Some((cache, ())) = first(stack, interpolated, &|component| {
        matches!(
            component,
            ChunkNoiseFunctionComponent::Chunk(ChunkSpecificNoiseFunctionComponent::Cache(_))
        )
        .then_some(())
    }) else {
        return top;
    };

    let mut sampled = DensityBuffer::acquire(&cells);
    ChunkNoiseFunctionComponent::sample_volume_from_stack(
        &mut stack[..=cache],
        &mut sampled,
        &cells,
    );
    let terrain = Terrain {
        interpolated,
        cache,
        levels: (0..cells.size_y)
            .map(|y| Bounds::of_values(sampled.iter().skip(y).step_by(cells.size_y).copied()))
            .collect(),
    };

    for cell in (0..cells.size_y - 1).rev() {
        let slab = Slab {
            volume,
            terrain: &terrain,
            cell,
            min_y: cells.block_y(cell),
            max_y: cells.block_y(cell + 1),
        };
        let is_open = slab.bounds(stack, root).max < -ROUNDING_MARGIN;
        if !is_open {
            return slab.max_y.min(top);
        }
    }
    volume.min_block_y
}

fn first<T>(
    stack: &[ChunkNoiseFunctionComponent],
    root: usize,
    find: &impl Fn(&ChunkNoiseFunctionComponent) -> Option<T>,
) -> Option<(usize, T)> {
    let mut seen = vec![false; root + 1];
    let mut pending = vec![root];
    while let Some(index) = pending.pop() {
        if std::mem::replace(&mut seen[index], true) {
            continue;
        }
        if let Some(found) = find(&stack[index]) {
            return Some((index, found));
        }
        pending.extend(inputs(&stack[index]).into_iter().rev());
    }
    None
}

fn inputs(component: &ChunkNoiseFunctionComponent) -> Vec<usize> {
    use DependentProtoNoiseFunctionComponent as Dependent;
    match component {
        ChunkNoiseFunctionComponent::PassThrough(pass) => vec![pass.input_index()],
        ChunkNoiseFunctionComponent::Chunk(ChunkSpecificNoiseFunctionComponent::Cache(cache)) => {
            vec![cache.input_index]
        }
        ChunkNoiseFunctionComponent::Chunk(ChunkSpecificNoiseFunctionComponent::Interpolated(
            interpolated,
        )) => vec![interpolated.input_index],
        ChunkNoiseFunctionComponent::Dependent(dependent) => match dependent {
            Dependent::Linear(linear) => vec![linear.input_index],
            Dependent::Unary(unary) => vec![unary.input_index],
            Dependent::Clamp(clamp) => vec![clamp.input_index],
            Dependent::Binary(binary) => vec![binary.input1_index, binary.input2_index],
            Dependent::Lerp(lerp) => vec![lerp.alpha_index, lerp.first_index, lerp.second_index],
            Dependent::RangeChoice(choice) => {
                vec![
                    choice.input_index,
                    choice.when_in_index,
                    choice.when_out_index,
                ]
            }
            _ => Vec::new(),
        },
        _ => Vec::new(),
    }
}

impl Slab<'_> {
    fn bounds(&self, stack: &[ChunkNoiseFunctionComponent], index: usize) -> Bounds {
        let component = &stack[index];
        match component {
            ChunkNoiseFunctionComponent::PassThrough(pass) => {
                self.bounds(stack, pass.input_index())
            }
            ChunkNoiseFunctionComponent::Independent(
                IndependentProtoNoiseFunctionComponent::Gradient(gradient),
            ) => self.gradient(gradient),
            ChunkNoiseFunctionComponent::Dependent(dependent) => self.dependent(stack, dependent),
            ChunkNoiseFunctionComponent::Chunk(chunk) => match chunk {
                ChunkSpecificNoiseFunctionComponent::Cache(_) if index == self.terrain.cache => {
                    let levels = &self.terrain.levels;
                    levels[self.cell].hull(levels[self.cell + 1])
                }
                ChunkSpecificNoiseFunctionComponent::Interpolated(Interpolated {
                    input_index,
                    ..
                }) if index == self.terrain.interpolated => self.bounds(stack, *input_index),
                ChunkSpecificNoiseFunctionComponent::Beardifier(beardifier)
                    if !beardifier.reaches(self.volume, self.min_y, self.max_y) =>
                {
                    Bounds::exactly(0.0)
                }
                _ => Bounds::of(component),
            },
            ChunkNoiseFunctionComponent::Independent(_) => Bounds::of(component),
        }
    }

    fn gradient(&self, gradient: &Gradient) -> Bounds {
        match gradient.data.tiling {
            Tiling::ClampToEdge if gradient.is_vertical() => {
                Bounds::of_values([gradient.compute(self.min_y), gradient.compute(self.max_y)])
            }
            _ => Bounds::of(gradient),
        }
    }

    fn dependent(
        &self,
        stack: &[ChunkNoiseFunctionComponent],
        dependent: &DependentProtoNoiseFunctionComponent,
    ) -> Bounds {
        use DependentProtoNoiseFunctionComponent as Dependent;
        match dependent {
            Dependent::Linear(linear) => {
                let input = self.bounds(stack, linear.input_index);
                match linear.data.operation {
                    LinearOperation::Add | LinearOperation::Mul => {
                        input.through(|value| linear.data.apply_density(value))
                    }
                }
            }
            Dependent::Clamp(clamp) => self
                .bounds(stack, clamp.input_index)
                .through(|value| clamp.data.apply_density(value)),
            Dependent::Unary(unary) => {
                let input = self.bounds(stack, unary.input_index);
                match unary.data.operation {
                    UnaryOperation::Abs => input.magnitude(),
                    UnaryOperation::Square => input
                        .magnitude()
                        .through(|value| unary.data.apply_density(value)),
                    UnaryOperation::Cube
                    | UnaryOperation::HalfNegative
                    | UnaryOperation::QuarterNegative
                    | UnaryOperation::Squeeze
                    | UnaryOperation::Negate
                    | UnaryOperation::Sign => {
                        input.through(|value| unary.data.apply_density(value))
                    }
                    UnaryOperation::Invert | UnaryOperation::Sqrt | UnaryOperation::Log => {
                        Bounds::of(unary)
                    }
                }
            }
            Dependent::Binary(binary) => {
                let first = self.bounds(stack, binary.input1_index);
                let second = self.bounds(stack, binary.input2_index);
                match binary.data.operation {
                    BinaryOperation::Add => Bounds {
                        min: first.min + second.min,
                        max: first.max + second.max,
                    },
                    BinaryOperation::Sub => Bounds {
                        min: first.min - second.max,
                        max: first.max - second.min,
                    },
                    BinaryOperation::Mul => first.times(second),
                    BinaryOperation::Min => Bounds {
                        min: first.min.min(second.min),
                        max: first.max.min(second.max),
                    },
                    BinaryOperation::Max => Bounds {
                        min: first.min.max(second.min),
                        max: first.max.max(second.max),
                    },
                    BinaryOperation::Div | BinaryOperation::Pow => Bounds::of(binary),
                }
            }
            Dependent::Lerp(lerp) => {
                let alpha = self.bounds(stack, lerp.alpha_index);
                if alpha == Bounds::exactly(1.0) {
                    self.bounds(stack, lerp.second_index)
                } else if alpha == Bounds::exactly(0.0) {
                    self.bounds(stack, lerp.first_index)
                } else if alpha.min >= 0.0 && alpha.max <= 1.0 {
                    self.bounds(stack, lerp.first_index)
                        .hull(self.bounds(stack, lerp.second_index))
                } else {
                    Bounds::of(lerp)
                }
            }
            Dependent::RangeChoice(choice) => {
                let input = self.bounds(stack, choice.input_index);
                let (from, to) = (choice.data.min_inclusive, choice.data.max_exclusive);
                if input.min >= from && input.max < to {
                    self.bounds(stack, choice.when_in_index)
                } else if input.max < from || input.min >= to {
                    self.bounds(stack, choice.when_out_index)
                } else {
                    self.bounds(stack, choice.when_in_index)
                        .hull(self.bounds(stack, choice.when_out_index))
                }
            }
            _ => Bounds::of(dependent),
        }
    }
}

#[cfg(test)]
mod tests {
    use pumpkin_data::noise_router::BaseNoiseRouters;

    use crate::generation::{
        GlobalRandomConfig,
        noise::router::{
            chunk_density_function::ChunkNoiseFunctionBuilderOptions,
            chunk_noise_router::ChunkNoiseRouter,
            density_volume::{DensityBuffer, DensityVolume},
            proto_noise_router::ProtoNoiseRouters,
        },
    };

    const HEIGHT: usize = 384;

    fn density(router: &mut ChunkNoiseRouter, volume: &DensityVolume) -> DensityBuffer {
        let mut density = DensityBuffer::acquire(volume);
        router.final_density_volume(&mut density, volume);
        density
    }

    fn check(settings: &str) {
        let random_config = GlobalRandomConfig::new(3, false);
        let base = BaseNoiseRouters::from_name(settings).unwrap();
        let routers = ProtoNoiseRouters::generate(base, &random_config);
        let options = ChunkNoiseFunctionBuilderOptions::new(Vec::new(), Vec::new(), None);
        let mut blocks_skipped = 0;
        for (chunk_x, chunk_z) in (0..24).map(|chunk| (chunk * 37 - 400, chunk * 91 - 900)) {
            let whole =
                DensityVolume::with_block_step(16, HEIGHT, 16, chunk_x * 16, -64, chunk_z * 16);
            let expected = density(
                &mut ChunkNoiseRouter::generate_without_veins(&routers.noise, &options),
                &whole,
            );

            let mut router = ChunkNoiseRouter::generate_without_veins(&routers.noise, &options);
            let ceiling = router.final_density_ceiling(&whole);
            let mut below = whole;
            below.size_y = (ceiling - whole.min_block_y) as usize;
            let actual = density(&mut router, &below);

            for (expected, actual) in expected
                .chunks_exact(HEIGHT)
                .zip(actual.chunks_exact(below.size_y))
            {
                let (expected, sky) = expected.split_at(below.size_y);
                assert!(
                    expected
                        .iter()
                        .map(|v| v.to_bits())
                        .eq(actual.iter().map(|v| v.to_bits()))
                );
                assert!(sky.iter().all(|density| *density <= 0.0));
            }
            blocks_skipped += HEIGHT - below.size_y;
        }
        let skipped = blocks_skipped / 24;
        assert!(
            skipped > 100,
            "{settings} skips {skipped} of {HEIGHT} blocks"
        );
    }

    #[test]
    fn overworld_density_is_never_solid_above_its_ceiling() {
        check("minecraft:overworld");
    }

    #[test]
    fn tectonic_density_is_never_solid_above_its_ceiling() {
        check("tectonic:overworld");
    }
}
