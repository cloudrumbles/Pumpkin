pub const REQUEST: &str = "ironore:lod_region_request";
pub const RESPONSE: &str = "ironore:lod_region_batch";
pub const SCOPE_REQUEST: &str = "ironore:lod_region_scope";
pub const SCOPE_RESPONSE: &str = "ironore:lod_region_identity";
pub const VERSION: u8 = 1;
pub const MAX_REGIONS: usize = 256;
pub const MAX_PLAN_REGIONS: usize = 16_384;
pub const MAX_SPAN: i32 = 32;
pub const KNOT_SIDE: usize = 5;
pub const KNOTS: usize = KNOT_SIDE * KNOT_SIDE;
const WORLD_CHUNKS: i32 = 1_875_000;
const HEADER: usize = 51;
const SPEC_BYTES: usize = 9;
const TILE_BYTES: usize = SPEC_BYTES + 2 * KNOTS;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RegionSpec {
    x: i32,
    z: i32,
    span: u8,
}

impl RegionSpec {
    pub fn new(x: i32, z: i32, span: u8) -> Result<Self, &'static str> {
        let side = i32::from(span);
        if !matches!(span, 1 | 2 | 4 | 8 | 16 | 32)
            || !(-WORLD_CHUNKS..WORLD_CHUNKS).contains(&x)
            || !(-WORLD_CHUNKS..WORLD_CHUNKS).contains(&z)
            || x.rem_euclid(side) != 0
            || z.rem_euclid(side) != 0
            || x + side > WORLD_CHUNKS
            || z + side > WORLD_CHUNKS
        {
            return Err("invalid aligned preview region");
        }
        Ok(Self { x, z, span })
    }

    pub fn origin(self) -> (i32, i32) {
        (self.x, self.z)
    }

    pub fn span(self) -> u8 {
        self.span
    }

    pub fn contains(self, (x, z): (i32, i32)) -> bool {
        let s = i32::from(self.span);
        x >= self.x && x < self.x + s && z >= self.z && z < self.z + s
    }

    pub fn overlaps(self, other: Self) -> bool {
        let a = i32::from(self.span);
        let b = i32::from(other.span);
        self.x < other.x + b && other.x < self.x + a && self.z < other.z + b && other.z < self.z + a
    }

    pub fn within(self, centre: (i32, i32), radius: u32) -> bool {
        let (_, max) = distances(self.x, self.z, i32::from(self.span), centre);
        max <= i64::from(radius).saturating_mul(i64::from(radius))
    }

    pub fn knot(self, index: usize) -> Option<(i32, i32)> {
        if index >= KNOTS {
            return None;
        }
        let step = i32::from(self.span) * 4;
        Some((
            self.x * 16 + (index % KNOT_SIDE) as i32 * step,
            self.z * 16 + (index / KNOT_SIDE) as i32 * step,
        ))
    }

    fn encode(self, out: &mut Vec<u8>) {
        out.extend(self.x.to_be_bytes());
        out.extend(self.z.to_be_bytes());
        out.push(self.span);
    }

    fn decode(bytes: &[u8]) -> Result<Self, &'static str> {
        if bytes.len() != SPEC_BYTES {
            return Err("invalid region spec length");
        }
        Self::new(
            i32::from_be_bytes(bytes[..4].try_into().unwrap()),
            i32::from_be_bytes(bytes[4..8].try_into().unwrap()),
            bytes[8],
        )
    }
}

fn distances(x: i32, z: i32, side: i32, (cx, cz): (i32, i32)) -> (i64, i64) {
    let axis = |lo: i32, centre: i32| {
        let a = i64::from(lo) - i64::from(centre);
        let b = a + i64::from(side) - 1;
        let near = if a <= 0 && b >= 0 {
            0
        } else {
            a.abs().min(b.abs())
        };
        let far = a.abs().max(b.abs());
        (near, far)
    };
    let (nx, fx) = axis(x, cx);
    let (nz, fz) = axis(z, cz);
    let squared = |a: i64, b: i64| a.saturating_mul(a).saturating_add(b.saturating_mul(b));
    (squared(nx, nz), squared(fx, fz))
}

pub fn plan(centre: (i32, i32), radius: u32, near: u32) -> Result<Vec<RegionSpec>, &'static str> {
    RegionSpec::new(centre.0, centre.1, 1)?;
    if radius > 512 || near >= radius {
        return Err("invalid regional preview annulus");
    }
    let r = radius as i32;
    let n2 = i64::from(near).pow(2);
    let r2 = i64::from(radius).pow(2);
    let mut stack = Vec::new();
    let lo_x = (centre.0 - r).div_euclid(MAX_SPAN);
    let hi_x = (centre.0 + r).div_euclid(MAX_SPAN);
    let lo_z = (centre.1 - r).div_euclid(MAX_SPAN);
    let hi_z = (centre.1 + r).div_euclid(MAX_SPAN);
    for z in lo_z..=hi_z {
        for x in lo_x..=hi_x {
            stack.push((x * MAX_SPAN, z * MAX_SPAN, MAX_SPAN));
        }
    }
    let mut regions = Vec::new();
    while let Some((x, z, side)) = stack.pop() {
        let (min, max) = distances(x, z, side, centre);
        if min > r2
            || max <= n2
            || x >= WORLD_CHUNKS
            || z >= WORLD_CHUNKS
            || x + side <= -WORLD_CHUNKS
            || z + side <= -WORLD_CHUNKS
        {
            continue;
        }
        if max <= r2
            && min > n2
            && (side == 1 || min >= i64::from(8 * side).pow(2))
            && let Ok(spec) = RegionSpec::new(x, z, side as u8)
        {
            if regions.len() == MAX_PLAN_REGIONS {
                return Err("regional preview plan exceeds bounded capacity");
            }
            regions.push(spec);
            continue;
        }
        if side == 1 {
            return Err("unrepresentable regional preview cell");
        }
        let half = side / 2;
        for dz in [0, half] {
            for dx in [0, half] {
                stack.push((x + dx, z + dz, half));
            }
        }
    }
    regions.sort_unstable_by_key(|s| (distances(s.x, s.z, i32::from(s.span), centre).0, *s));
    Ok(regions)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RegionTile {
    pub spec: RegionSpec,
    heights: [i16; KNOTS],
}

impl RegionTile {
    pub fn new(spec: RegionSpec, heights: [i16; KNOTS]) -> Self {
        Self { spec, heights }
    }

    pub fn heights(&self) -> &[i16; KNOTS] {
        &self.heights
    }

    fn encode(&self, out: &mut Vec<u8>) {
        self.spec.encode(out);
        for h in self.heights {
            out.extend(h.to_be_bytes());
        }
    }

    fn decode(bytes: &[u8]) -> Result<Self, &'static str> {
        if bytes.len() != TILE_BYTES {
            return Err("invalid region tile length");
        }
        let spec = RegionSpec::decode(&bytes[..SPEC_BYTES])?;
        let heights = std::array::from_fn(|i| {
            let start = SPEC_BYTES + 2 * i;
            i16::from_be_bytes(bytes[start..start + 2].try_into().unwrap())
        });
        Ok(Self::new(spec, heights))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    epoch: u64,
    id: u64,
    scope: [u8; 32],
    regions: Vec<RegionSpec>,
}

fn validate_regions(regions: &[RegionSpec]) -> Result<(), &'static str> {
    if regions.is_empty() || regions.len() > MAX_REGIONS {
        return Err("invalid region count");
    }
    for (i, region) in regions.iter().enumerate() {
        if regions[..i].iter().any(|other| region.overlaps(*other)) {
            return Err("overlapping preview regions");
        }
    }
    Ok(())
}

impl Request {
    pub fn new(
        epoch: u64,
        id: u64,
        scope: [u8; 32],
        regions: Vec<RegionSpec>,
    ) -> Result<Self, &'static str> {
        if epoch == 0 || id == 0 || scope == [0; 32] {
            return Err("invalid regional preview identity");
        }
        validate_regions(&regions)?;
        Ok(Self {
            epoch,
            id,
            scope,
            regions,
        })
    }

    pub fn regions(&self) -> &[RegionSpec] {
        &self.regions
    }
    pub fn scope(&self) -> [u8; 32] {
        self.scope
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut out = header(self.epoch, self.id, self.scope, self.regions.len());
        for spec in &self.regions {
            spec.encode(&mut out);
        }
        out
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, &'static str> {
        let (epoch, id, scope, count) = parse_header(bytes)?;
        if bytes.len() != HEADER + SPEC_BYTES * count {
            return Err("wrong regional request length");
        }
        let regions = bytes[HEADER..]
            .chunks_exact(SPEC_BYTES)
            .map(RegionSpec::decode)
            .collect::<Result<Vec<_>, _>>()?;
        Self::new(epoch, id, scope, regions)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Unavailable {
    Busy = 1,
    Unsupported = 2,
    Stale = 3,
    Failed = 4,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Response {
    epoch: u64,
    id: u64,
    scope: [u8; 32],
    result: Result<Vec<RegionTile>, Unavailable>,
}

impl Response {
    pub fn ready(request: &Request, tiles: Vec<RegionTile>) -> Result<Self, &'static str> {
        let out = Self {
            epoch: request.epoch,
            id: request.id,
            scope: request.scope,
            result: Ok(tiles),
        };
        out.validate_for(request)?;
        Ok(out)
    }

    pub fn unavailable(request: &Request, reason: Unavailable) -> Self {
        Self {
            epoch: request.epoch,
            id: request.id,
            scope: request.scope,
            result: Err(reason),
        }
    }

    pub fn result(&self) -> &Result<Vec<RegionTile>, Unavailable> {
        &self.result
    }

    pub fn validate_for(&self, request: &Request) -> Result<(), &'static str> {
        if (self.epoch, self.id, self.scope) != (request.epoch, request.id, request.scope) {
            return Err("regional preview identity mismatch");
        }
        if let Ok(tiles) = &self.result {
            if tiles.len() != request.regions.len()
                || !tiles
                    .iter()
                    .zip(&request.regions)
                    .all(|(tile, spec)| tile.spec == *spec)
            {
                return Err("regional preview footprint mismatch");
            }
        }
        Ok(())
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut out = header(
            self.epoch,
            self.id,
            self.scope,
            self.result.as_ref().map_or(0, Vec::len),
        );
        match &self.result {
            Ok(tiles) => {
                out.push(0);
                for tile in tiles {
                    tile.encode(&mut out);
                }
            }
            Err(reason) => out.push(*reason as u8),
        }
        out
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, &'static str> {
        let (epoch, id, scope, count) = parse_header(bytes)?;
        let (&status, body) = bytes[HEADER..]
            .split_first()
            .ok_or("missing regional response status")?;
        let result = if status == 0 {
            if count == 0 || body.len() != count * TILE_BYTES {
                return Err("wrong regional response length");
            }
            let tiles = body
                .chunks_exact(TILE_BYTES)
                .map(RegionTile::decode)
                .collect::<Result<Vec<_>, _>>()?;
            validate_regions(&tiles.iter().map(|t| t.spec).collect::<Vec<_>>())?;
            Ok(tiles)
        } else {
            if count != 0 || !body.is_empty() {
                return Err("unavailable response contains data");
            }
            Err(match status {
                1 => Unavailable::Busy,
                2 => Unavailable::Unsupported,
                3 => Unavailable::Stale,
                4 => Unavailable::Failed,
                _ => return Err("unknown regional status"),
            })
        };
        Ok(Self {
            epoch,
            id,
            scope,
            result,
        })
    }
}

fn header(epoch: u64, id: u64, scope: [u8; 32], count: usize) -> Vec<u8> {
    let mut bytes = vec![VERSION];
    bytes.extend(epoch.to_be_bytes());
    bytes.extend(id.to_be_bytes());
    bytes.extend((count as u16).to_be_bytes());
    bytes.extend(scope);
    bytes
}

fn parse_header(bytes: &[u8]) -> Result<(u64, u64, [u8; 32], usize), &'static str> {
    if bytes.len() < HEADER || bytes[0] != VERSION {
        return Err("invalid regional header");
    }
    let epoch = u64::from_be_bytes(bytes[1..9].try_into().unwrap());
    let id = u64::from_be_bytes(bytes[9..17].try_into().unwrap());
    let count = usize::from(u16::from_be_bytes(bytes[17..19].try_into().unwrap()));
    let scope = bytes[19..51].try_into().unwrap();
    if epoch == 0 || id == 0 || scope == [0; 32] || count > MAX_REGIONS {
        return Err("invalid regional header");
    }
    Ok((epoch, id, scope, count))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_partition(centre: (i32, i32), radius: u32, near: u32) -> usize {
        let regions = plan(centre, radius, near).unwrap();
        let r = radius as i32;
        let width = (2 * r + 1) as usize;
        let mut visits = vec![0u8; width * width];
        for region in &regions {
            let (x, z) = region.origin();
            let side = i32::from(region.span());
            assert!(region.within(centre, radius));
            for dz in 0..side {
                for dx in 0..side {
                    let px = x + dx - centre.0 + r;
                    let pz = z + dz - centre.1 + r;
                    visits[pz as usize * width + px as usize] += 1;
                }
            }
        }
        for dz in -r..=r {
            for dx in -r..=r {
                let d2 = dx * dx + dz * dz;
                let want = d2 > (near * near) as i32
                    && d2 <= r * r
                    && (-WORLD_CHUNKS..WORLD_CHUNKS).contains(&(centre.0 + dx))
                    && (-WORLD_CHUNKS..WORLD_CHUNKS).contains(&(centre.1 + dz));
                assert_eq!(
                    visits[(dz + r) as usize * width + (dx + r) as usize],
                    u8::from(want)
                );
            }
        }
        regions.len()
    }

    #[test]
    fn exact_horizon_partition_and_bound() {
        for centre in [(0, 0), (-17, 31), (15, -16), (1_874_999, -1_874_999)] {
            let count = assert_partition(centre, 512, 12);
            assert!(count < 9_000, "{centre:?}: {count}");
        }
        assert_eq!(assert_partition((0, 0), 512, 12), 7674);
    }

    #[test]
    fn exact_small_and_thin_annuli() {
        for r in [1, 2, 15, 32, 65, 192, 512] {
            assert_partition((-1, -17), r, r - 1);
        }
        assert!(plan((0, 0), 513, 12).is_err());
        assert!(plan((0, 0), 12, 12).is_err());
    }

    #[test]
    fn aligned_coordinates_and_shared_knots() {
        assert!(RegionSpec::new(-1, 0, 2).is_err());
        assert!(RegionSpec::new(0, 0, 3).is_err());
        let a = RegionSpec::new(-32, 0, 32).unwrap();
        let b = RegionSpec::new(0, 0, 16).unwrap();
        assert!(!a.overlaps(b));
        assert_eq!(a.knot(4), b.knot(0));
        assert_eq!(a.knot(9), b.knot(10));
        assert!(a.knot(KNOTS).is_none());
    }

    #[test]
    fn strict_wire_roundtrip_and_identity() {
        let a = RegionSpec::new(-32, 0, 32).unwrap();
        let b = RegionSpec::new(0, 0, 16).unwrap();
        let request = Request::new(1, 2, [9; 32], vec![a, b]).unwrap();
        assert_eq!(Request::decode(&request.encode()), Ok(request.clone()));
        let tiles = vec![
            RegionTile::new(a, [70; KNOTS]),
            RegionTile::new(b, [-1; KNOTS]),
        ];
        let response = Response::ready(&request, tiles.clone()).unwrap();
        let wire = response.encode();
        assert_eq!(Response::decode(&wire), Ok(response.clone()));
        assert!(Response::decode(&wire[..wire.len() - 1]).is_err());
        assert!(Response::decode(&[wire.clone(), vec![0]].concat()).is_err());
        assert!(Response::ready(&request, vec![tiles[1].clone(), tiles[0].clone()]).is_err());
        let stale = Request::new(2, 2, [9; 32], vec![a, b]).unwrap();
        assert!(response.validate_for(&stale).is_err());
        let other = Request::new(1, 2, [8; 32], vec![a, b]).unwrap();
        assert!(response.validate_for(&other).is_err());
        let denied = Response::unavailable(&request, Unavailable::Busy);
        assert_eq!(Response::decode(&denied.encode()), Ok(denied));
        assert!(
            Request::new(1, 2, [9; 32], vec![a, RegionSpec::new(-16, 0, 16).unwrap()]).is_err()
        );
        assert!(Request::new(1, 2, [9; 32], vec![a; MAX_REGIONS + 1]).is_err());
    }
}
