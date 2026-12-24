use pumpkin_data::noise_router::{SplinePoint, SplineRepr};
use pumpkin_util::math::vector3::Vector3;

use crate::generation::noise::router::{
    chunk_noise_router::{ChunkNoiseFunctionComponent, StaticChunkNoiseFunctionComponentImpl},
    density_volume::{DensityBuffer, DensityVolume},
    proto_noise_router::ProtoNoiseFunctionComponent,
};

use super::NoiseFunctionComponentRange;

const fn sample_outside_range(
    point: &SplinePoint,
    sample_location: f32,
    last_known_sample: f32,
) -> f32 {
    if point.derivative == 0f32 {
        last_known_sample
    } else {
        point.derivative * (sample_location - point.location) + last_known_sample
    }
}

fn calculate_min_and_max(
    spline: &SplineRepr,
    component_stack: &[ProtoNoiseFunctionComponent],
) -> (f32, f32) {
    match spline {
        SplineRepr::Fixed { value } => (*value, *value),
        SplineRepr::Standard {
            location_function_index,
            points,
        } => {
            let mut min = f32::INFINITY;
            let mut max = f32::NEG_INFINITY;

            let input_function = &component_stack[*location_function_index];
            let input_max = input_function.max();
            let input_min = input_function.min();

            let Some(first_point) = points.first() else {
                return (0.0, 0.0);
            };
            if input_min < first_point.location {
                let (point_min, point_max) =
                    calculate_min_and_max(first_point.value, component_stack);
                let sample_min = sample_outside_range(first_point, input_min, point_min);
                let sample_max = sample_outside_range(first_point, input_min, point_max);

                min = min.min(sample_min.min(sample_max));
                max = max.max(sample_min.max(sample_max));
            }

            let Some(last_point) = points.last() else {
                return (min, max);
            };
            if input_max > last_point.location {
                let (point_min, point_max) =
                    calculate_min_and_max(last_point.value, component_stack);
                let sample_min = sample_outside_range(last_point, input_max, point_min);
                let sample_max = sample_outside_range(last_point, input_max, point_max);

                min = min.min(sample_min.min(sample_max));
                max = max.max(sample_min.max(sample_max));
            }

            for point in *points {
                let (point_min, point_max) = calculate_min_and_max(point.value, component_stack);
                min = min.min(point_min);
                max = max.max(point_max);
            }

            for window in points.windows(2) {
                let point_1 = &window[0];
                let point_2 = &window[1];

                if point_1.derivative != 0.0 || point_2.derivative != 0.0 {
                    let location_delta = point_2.location - point_1.location;

                    let (point_1_min, point_1_max) =
                        calculate_min_and_max(point_1.value, component_stack);
                    let (point_2_min, point_2_max) =
                        calculate_min_and_max(point_2.value, component_stack);

                    let point_1_partial = point_1.derivative * location_delta;
                    let point_2_partial = point_2.derivative * location_delta;

                    let points_min = point_1_min.min(point_2_min);
                    let points_max = point_1_max.max(point_2_max);

                    let z = point_1_partial - point_2_max + point_1_min;
                    let aa = point_1_partial - point_2_min + point_1_max;
                    let ab = -point_2_partial + point_2_min - point_1_max;
                    let ac = -point_2_partial + point_2_max - point_1_max;

                    let ad = z.min(ab);
                    let ae = aa.max(ac);

                    min = min.min(points_min + 0.25 * ad);
                    max = max.max(points_max + 0.25 * ae);
                }
            }

            (min, max)
        }
    }
}

#[inline]
fn sample_spline_with(spline: &SplineRepr, location_of: &mut impl FnMut(usize) -> f32) -> f32 {
    match spline {
        SplineRepr::Fixed { value } => *value,
        SplineRepr::Standard {
            location_function_index,
            points,
        } => {
            let location = location_of(*location_function_index);

            let n = points.len();
            let index_greater_than_x = points.partition_point(|p| location >= p.location);

            if index_greater_than_x == 0 {
                let point = &points[0];
                let val = sample_spline_with(point.value, location_of);
                return val + point.derivative * (location - point.location);
            }

            if index_greater_than_x == n {
                let point = &points[n - 1];
                let val = sample_spline_with(point.value, location_of);
                return val + point.derivative * (location - point.location);
            }

            let previous = &points[index_greater_than_x - 1];
            let current = &points[index_greater_than_x];

            let start_x = previous.location;
            let end_x = current.location;

            let start_value = sample_spline_with(previous.value, location_of);
            let end_value = sample_spline_with(current.value, location_of);

            let start_derivative = previous.derivative;
            let end_derivative = current.derivative;

            let t = (location - start_x) / (end_x - start_x);

            let h00 = (1.0 + 2.0 * t) * (1.0 - t) * (1.0 - t);
            let h10 = t * (1.0 - t) * (1.0 - t);
            let h01 = t * t * (3.0 - 2.0 * t);
            let h11 = t * t * (t - 1.0);

            h00.mul_add(
                start_value,
                h10.mul_add(
                    start_derivative * (end_x - start_x),
                    h01.mul_add(end_value, h11 * (end_derivative * (end_x - start_x))),
                ),
            )
        }
    }
}

const BATCH: usize = 32;

type Batch = [f32; BATCH];

fn extend_batch(point: &SplinePoint, locations: &Batch, values: &Batch) -> Batch {
    std::array::from_fn(|lane| values[lane] + point.derivative * (locations[lane] - point.location))
}

fn curve_batch(
    previous: &SplinePoint,
    current: &SplinePoint,
    locations: &Batch,
    start_values: &Batch,
    end_values: &Batch,
) -> Batch {
    let width = current.location - previous.location;
    let start_slope = previous.derivative * width;
    let end_slope = current.derivative * width;
    std::array::from_fn(|lane| {
        let t = (locations[lane] - previous.location) / width;
        let h00 = (1.0 + 2.0 * t) * (1.0 - t) * (1.0 - t);
        let h10 = t * (1.0 - t) * (1.0 - t);
        let h01 = t * t * (3.0 - 2.0 * t);
        let h11 = t * t * (t - 1.0);
        h00.mul_add(
            start_values[lane],
            h10.mul_add(start_slope, h01.mul_add(end_values[lane], h11 * end_slope)),
        )
    })
}

fn sample_spline_batch(
    spline: &SplineRepr,
    live: u32,
    locations_of: &mut impl FnMut(usize) -> Batch,
) -> Batch {
    let (location_function_index, points) = match spline {
        SplineRepr::Fixed { value } => return [*value; BATCH],
        SplineRepr::Standard {
            location_function_index,
            points,
        } => (*location_function_index, *points),
    };
    let locations = locations_of(location_function_index);
    let mut segments = [0u32; BATCH];
    for point in points {
        for lane in 0..BATCH {
            segments[lane] += u32::from(locations[lane] >= point.location);
        }
    }

    let mut values = [0.0; BATCH];
    let mut remaining = live;
    while remaining != 0 {
        let segment = (0..BATCH)
            .filter(|lane| remaining >> lane & 1 == 1)
            .map(|lane| segments[lane])
            .min()
            .unwrap_or(0);
        let inside = segments.iter().enumerate().fold(0u32, |mask, (lane, s)| {
            mask | (u32::from(*s == segment) << lane)
        }) & live;
        remaining &= !inside;

        let segment = segment as usize;
        let mut value_of =
            |index: usize| sample_spline_batch(points[index].value, inside, locations_of);
        let sampled = if segment == 0 {
            extend_batch(&points[0], &locations, &value_of(0))
        } else if segment == points.len() {
            extend_batch(&points[segment - 1], &locations, &value_of(segment - 1))
        } else {
            let start_values = value_of(segment - 1);
            let end_values = value_of(segment);
            curve_batch(
                &points[segment - 1],
                &points[segment],
                &locations,
                &start_values,
                &end_values,
            )
        };
        for lane in 0..BATCH {
            if segments[lane] as usize == segment {
                values[lane] = sampled[lane];
            }
        }
    }
    values
}

#[derive(Clone, Copy)]
pub struct SplineFunction {
    spline: &'static SplineRepr,
    min_value: f32,
    max_value: f32,
}

impl SplineFunction {
    pub fn new(
        spline: &'static SplineRepr,
        component_stack: &[ProtoNoiseFunctionComponent],
    ) -> Self {
        let (min_value, max_value) = calculate_min_and_max(spline, component_stack);
        Self {
            spline,
            min_value,
            max_value,
        }
    }
}

impl StaticChunkNoiseFunctionComponentImpl for SplineFunction {
    #[inline]
    fn sample(
        &self,
        component_stack: &mut [ChunkNoiseFunctionComponent],
        pos: &Vector3<i32>,
    ) -> f32 {
        sample_spline_with(self.spline, &mut |index| {
            ChunkNoiseFunctionComponent::sample_from_stack(&mut component_stack[..=index], pos)
        })
    }

    fn sample_volume(
        &self,
        component_stack: &mut [ChunkNoiseFunctionComponent],
        buffer: &mut [f32],
        volume: &DensityVolume,
    ) {
        let mut coordinates: Vec<(usize, DensityBuffer)> = Vec::with_capacity(4);
        for (batch, values) in buffer.chunks_mut(BATCH).enumerate() {
            let start = batch * BATCH;
            let live = u32::MAX >> (BATCH - values.len());
            let sampled = sample_spline_batch(self.spline, live, &mut |location_index| {
                let position = coordinates
                    .iter()
                    .position(|(coordinate_index, _)| *coordinate_index == location_index)
                    .unwrap_or_else(|| {
                        let mut coordinate = DensityBuffer::acquire(volume);
                        ChunkNoiseFunctionComponent::sample_volume_from_stack(
                            &mut component_stack[..=location_index],
                            &mut coordinate,
                            volume,
                        );
                        coordinates.push((location_index, coordinate));
                        coordinates.len() - 1
                    });
                let mut locations = [0.0; BATCH];
                locations[..values.len()]
                    .copy_from_slice(&coordinates[position].1[start..start + values.len()]);
                locations
            });
            values.copy_from_slice(&sampled[..values.len()]);
        }
    }
}

impl NoiseFunctionComponentRange for SplineFunction {
    #[inline]
    fn min(&self) -> f32 {
        self.min_value
    }

    #[inline]
    fn max(&self) -> f32 {
        self.max_value
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pumpkin_data::noise_router::{
        BaseNoiseFunctionComponent, OVERWORLD_BASE_NOISE_ROUTER, TECTONIC_BASE_NOISE_ROUTER,
    };
    use pumpkin_util::random::{RandomImpl, xoroshiro128::Xoroshiro};

    #[test]
    fn a_batch_samples_every_lane_like_a_single_location() {
        let mut random = Xoroshiro::from_seed(7);
        let splines = [&OVERWORLD_BASE_NOISE_ROUTER, &TECTONIC_BASE_NOISE_ROUTER]
            .into_iter()
            .flat_map(|router| router.noise.full_component_stack)
            .filter_map(|component| match component {
                BaseNoiseFunctionComponent::Spline { spline } => Some(*spline),
                _ => None,
            });
        for spline in splines {
            for spread in [0.05, 3.0] {
                let mut locations: Vec<(usize, Batch)> = Vec::new();
                let mut locations_of = |index: usize| {
                    if let Some((_, batch)) = locations.iter().find(|(i, _)| *i == index) {
                        return *batch;
                    }
                    let centre = random.next_f32() * 2.0 - 1.0;
                    let batch =
                        std::array::from_fn(|_| centre + (random.next_f32() - 0.5) * spread);
                    locations.push((index, batch));
                    batch
                };
                let live = 0x01FF_FFFF;
                let sampled = sample_spline_batch(spline, live, &mut locations_of);
                for lane in (0..BATCH).filter(|lane| live >> lane & 1 == 1) {
                    let expected =
                        sample_spline_with(spline, &mut |index| locations_of(index)[lane]);
                    assert_eq!(sampled[lane].to_bits(), expected.to_bits());
                }
            }
        }
    }
}
