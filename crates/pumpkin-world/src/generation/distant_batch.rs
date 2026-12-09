//! Bounded pull protocol for *provisional* Pumpkin terrain.
//! This file and distant_tile.rs are mirrored in the Pumpkin fork.
//! No field in these messages is a canonical generation-journal sequence.

use std::collections::HashSet;

use super::distant_tile::HeightTile;

pub const REQUEST: &str = "ironore:lod_height_request";
pub const RESPONSE: &str = "ironore:lod_height_batch";
pub const MAX_TILES: usize = 256;
pub const VERSION: u8 = 2;
pub const SCOPE_REQUEST: &str = "ironore:lod_height_scope";
pub const SCOPE_RESPONSE: &str = "ironore:lod_height_identity";
pub type GeneratorScope = [u8; 32];
const HEADER: usize = 51; // version, epoch, request id, count, generator identity

/// Negotiation is separate from the canonical LOD journal. A server must
/// explicitly answer with the identity of the sampler it will use.
pub fn scope_request(epoch: u64) -> [u8; 9] {
    let mut bytes = [0; 9];
    bytes[0] = VERSION;
    bytes[1..].copy_from_slice(&epoch.to_be_bytes());
    bytes
}

pub fn decode_scope_request(bytes: &[u8]) -> Result<u64, &'static str> {
    if bytes.len() != 9 || bytes[0] != VERSION {
        return Err("invalid scope request");
    }
    let epoch = u64::from_be_bytes(bytes[1..].try_into().unwrap());
    if epoch == 0 {
        return Err("zero scope epoch");
    }
    Ok(epoch)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScopeResponse {
    pub epoch: u64,
    pub scope: Option<GeneratorScope>,
}

impl ScopeResponse {
    pub fn encode(self) -> [u8; 42] {
        let mut bytes = [0; 42];
        bytes[..9].copy_from_slice(&scope_request(self.epoch));
        if let Some(scope) = self.scope {
            bytes[9] = 1;
            bytes[10..].copy_from_slice(&scope);
        }
        bytes
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, &'static str> {
        if bytes.len() != 42 {
            return Err("invalid scope response length");
        }
        let epoch = decode_scope_request(&bytes[..9])?;
        let scope: GeneratorScope = bytes[10..].try_into().unwrap();
        match (bytes[9], scope == [0; 32]) {
            (0, true) => Ok(Self { epoch, scope: None }),
            (1, false) => Ok(Self {
                epoch,
                scope: Some(scope),
            }),
            _ => Err("invalid scope response"),
        }
    }
}
const WORLD_CHUNKS: i32 = 1_875_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TileSpec {
    pub x: i32,
    pub z: i32,
    pub step: u8,
}

impl TileSpec {
    pub fn new(x: i32, z: i32, step: u8) -> Result<Self, &'static str> {
        let out = Self { x, z, step };
        out.validate()?;
        Ok(out)
    }

    fn validate(self) -> Result<(), &'static str> {
        if !(-WORLD_CHUNKS..WORLD_CHUNKS).contains(&self.x)
            || !(-WORLD_CHUNKS..WORLD_CHUNKS).contains(&self.z)
            || !matches!(self.step, 4 | 8 | 16)
        {
            return Err("invalid tile coordinates or step");
        }
        Ok(())
    }

    /// Distance is checked against the server's own player position.
    pub fn within(self, centre: (i32, i32), radius: u32) -> bool {
        let dx = i128::from(self.x) - i128::from(centre.0);
        let dz = i128::from(self.z) - i128::from(centre.1);
        let r = i128::from(radius);
        dx * dx + dz * dz <= r * r
    }

    pub fn matches(self, tile: &HeightTile) -> bool {
        tile.chunk() == (self.x, self.z) && tile.step() == self.step
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    epoch: u64,
    id: u64,
    scope: GeneratorScope,
    tiles: Box<[TileSpec]>,
}

impl Request {
    pub fn new(
        epoch: u64,
        id: u64,
        scope: GeneratorScope,
        tiles: Vec<TileSpec>,
    ) -> Result<Self, &'static str> {
        if epoch == 0 || id == 0 || scope == [0; 32] || tiles.is_empty() || tiles.len() > MAX_TILES
        {
            return Err("invalid request identity or count");
        }
        let mut seen = HashSet::with_capacity(tiles.len());
        for &tile in &tiles {
            tile.validate()?;
            if !seen.insert((tile.x, tile.z)) {
                return Err("duplicate tile coordinate");
            }
        }
        Ok(Self {
            epoch,
            id,
            scope,
            tiles: tiles.into_boxed_slice(),
        })
    }

    pub fn epoch(&self) -> u64 {
        self.epoch
    }
    pub fn id(&self) -> u64 {
        self.id
    }
    pub fn scope(&self) -> GeneratorScope {
        self.scope
    }
    pub fn tiles(&self) -> &[TileSpec] {
        &self.tiles
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut out = header(self.epoch, self.id, self.scope, self.tiles.len());
        for tile in &self.tiles {
            out.extend(tile.x.to_be_bytes());
            out.extend(tile.z.to_be_bytes());
            out.push(tile.step);
        }
        out
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, &'static str> {
        let (epoch, id, scope, count) = parse_header(bytes)?;
        if count == 0 || bytes.len() != HEADER + 9 * count {
            return Err("wrong request length");
        }
        let tiles = bytes[HEADER..]
            .chunks_exact(9)
            .map(|b| TileSpec {
                x: i32::from_be_bytes(b[..4].try_into().unwrap()),
                z: i32::from_be_bytes(b[4..8].try_into().unwrap()),
                step: b[8],
            })
            .collect();
        Self::new(epoch, id, scope, tiles)
    }
}

/// No implied retry, no missing/air coverage claim and no journal advancement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Unavailable {
    Busy = 1,
    Unsupported = 2,
    Stale = 3,
    Failed = 4,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ResultTiles {
    Ready(Box<[HeightTile]>),
    Unavailable(Unavailable),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Response {
    epoch: u64,
    id: u64,
    scope: GeneratorScope,
    result: ResultTiles,
}

impl Response {
    pub fn ready(request: &Request, tiles: Vec<HeightTile>) -> Result<Self, &'static str> {
        let out = Self {
            epoch: request.epoch,
            id: request.id,
            scope: request.scope,
            result: ResultTiles::Ready(tiles.into_boxed_slice()),
        };
        out.validate_for(request)?;
        Ok(out)
    }

    pub fn unavailable(request: &Request, reason: Unavailable) -> Self {
        Self {
            epoch: request.epoch,
            id: request.id,
            scope: request.scope,
            result: ResultTiles::Unavailable(reason),
        }
    }

    pub fn epoch(&self) -> u64 {
        self.epoch
    }

    pub fn id(&self) -> u64 {
        self.id
    }

    pub fn result(&self) -> &ResultTiles {
        &self.result
    }

    pub fn validate_for(&self, request: &Request) -> Result<(), &'static str> {
        if (self.epoch, self.id, self.scope) != (request.epoch, request.id, request.scope) {
            return Err("response belongs to a different epoch, request or generator");
        }
        if let ResultTiles::Ready(tiles) = &self.result
            && (tiles.len() != request.tiles.len()
                || !request
                    .tiles
                    .iter()
                    .zip(tiles.iter())
                    .all(|(spec, tile)| spec.matches(tile)))
        {
            return Err("response does not match requested tiles");
        }
        Ok(())
    }

    pub fn encode(&self) -> Vec<u8> {
        match &self.result {
            ResultTiles::Unavailable(reason) => {
                let mut out = header(self.epoch, self.id, self.scope, 0);
                out.push(*reason as u8);
                out
            }
            ResultTiles::Ready(tiles) => {
                let mut out = header(self.epoch, self.id, self.scope, tiles.len());
                out.push(0);
                for tile in tiles {
                    let wire = tile.encode();
                    out.push(wire.len() as u8);
                    out.extend(wire);
                }
                out
            }
        }
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, &'static str> {
        let (epoch, id, scope, count) = parse_header(bytes)?;
        let (&status, mut rest) = bytes[HEADER..]
            .split_first()
            .ok_or("missing response status")?;
        let result = if status == 0 {
            if count == 0 || rest.len() > count * 61 {
                return Err("invalid response size");
            }
            let mut tiles = Vec::with_capacity(count);
            let mut seen = HashSet::with_capacity(count);
            for _ in 0..count {
                let (&len, tail) = rest.split_first().ok_or("missing tile length")?;
                let len = usize::from(len);
                if !matches!(len, 18 | 28 | 60) || tail.len() < len {
                    return Err("wrong tile length");
                }
                let tile = HeightTile::decode(&tail[..len]).map_err(|_| "invalid tile")?;
                let (x, z) = tile.chunk();
                TileSpec::new(x, z, tile.step())?;
                if !seen.insert((x, z)) {
                    return Err("duplicate response tile");
                }
                tiles.push(tile);
                rest = &tail[len..];
            }
            ResultTiles::Ready(tiles.into_boxed_slice())
        } else {
            if count != 0 {
                return Err("unavailable response contains tiles");
            }
            ResultTiles::Unavailable(match status {
                1 => Unavailable::Busy,
                2 => Unavailable::Unsupported,
                3 => Unavailable::Stale,
                4 => Unavailable::Failed,
                _ => return Err("unknown response status"),
            })
        };
        if !rest.is_empty() {
            return Err("trailing response bytes");
        }
        Ok(Self {
            epoch,
            id,
            scope,
            result,
        })
    }
}

fn header(epoch: u64, id: u64, scope: GeneratorScope, count: usize) -> Vec<u8> {
    let mut bytes = vec![VERSION];
    bytes.extend(epoch.to_be_bytes());
    bytes.extend(id.to_be_bytes());
    bytes.extend((count as u16).to_be_bytes());
    bytes.extend(scope);
    bytes
}

fn parse_header(bytes: &[u8]) -> Result<(u64, u64, GeneratorScope, usize), &'static str> {
    if bytes.len() < HEADER || bytes[0] != VERSION {
        return Err("invalid batch header");
    }
    let epoch = u64::from_be_bytes(bytes[1..9].try_into().unwrap());
    let id = u64::from_be_bytes(bytes[9..17].try_into().unwrap());
    let count = usize::from(u16::from_be_bytes(bytes[17..19].try_into().unwrap()));
    let scope: GeneratorScope = bytes[19..51].try_into().unwrap();
    if epoch == 0 || id == 0 || scope == [0; 32] || count > MAX_TILES {
        return Err("invalid batch header");
    }
    Ok((epoch, id, scope, count))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request() -> Request {
        Request::new(
            7,
            9,
            [7; 32],
            vec![
                TileSpec::new(-3, 5, 4).unwrap(),
                TileSpec::new(-2, 5, 16).unwrap(),
            ],
        )
        .unwrap()
    }

    #[test]
    fn exact_wire_and_roundtrip() {
        let req = request();
        let mut expected = vec![2, 0, 0, 0, 0, 0, 0, 0, 7, 0, 0, 0, 0, 0, 0, 0, 9, 0, 2];
        expected.extend([7; 32]);
        expected.extend([
            255, 255, 255, 253, 0, 0, 0, 5, 4, 255, 255, 255, 254, 0, 0, 0, 5, 16,
        ]);
        assert_eq!(req.encode(), expected);
        assert_eq!(Request::decode(&req.encode()), Ok(req.clone()));
        let reply = Response::ready(
            &req,
            vec![
                HeightTile::new(-3, 5, 4, vec![65; 25]).unwrap(),
                HeightTile::new(-2, 5, 16, vec![65; 4]).unwrap(),
            ],
        )
        .unwrap();
        let bytes = reply.encode();
        assert_eq!(bytes.len(), 132);
        assert_eq!(Response::decode(&bytes), Ok(reply.clone()));
        assert!(reply.validate_for(&req).is_ok());
        for n in 0..bytes.len() {
            assert!(Response::decode(&bytes[..n]).is_err());
        }
        let mut extra = bytes;
        extra.push(0);
        assert!(Response::decode(&extra).is_err());
    }

    #[test]
    fn refuses_duplicate_out_of_range_oversize_and_zero_identity() {
        let tile = TileSpec::new(1, 2, 4).unwrap();
        assert!(Request::new(1, 1, [7; 32], vec![tile, tile]).is_err());
        assert!(Request::new(1, 1, [7; 32], vec![tile; MAX_TILES + 1]).is_err());
        assert!(Request::new(0, 1, [7; 32], vec![tile]).is_err());
        assert!(Request::new(1, 1, [0; 32], vec![tile]).is_err());
        assert!(TileSpec::new(i32::MAX, 0, 4).is_err());
        assert!(TileSpec::new(0, 0, 1).is_err());
        assert!(!tile.within((i32::MIN, i32::MAX), 512));
        assert!(TileSpec::new(512, 0, 16).unwrap().within((0, 0), 512));
        assert!(!TileSpec::new(512, 1, 16).unwrap().within((0, 0), 512));
        let mut wire = request().encode();
        wire[17..19].copy_from_slice(&257u16.to_be_bytes());
        assert!(Request::decode(&wire).is_err());
    }

    #[test]
    fn delayed_or_mismatched_response_is_never_admitted() {
        let req = request();
        let reply = Response::unavailable(&req, Unavailable::Busy);
        assert_eq!(Response::decode(&reply.encode()), Ok(reply.clone()));
        let later = Request::new(8, 9, [7; 32], req.tiles().to_vec()).unwrap();
        assert!(reply.validate_for(&later).is_err());
        let wrong_scope = Request::new(7, 9, [8; 32], req.tiles().to_vec()).unwrap();
        assert!(reply.validate_for(&wrong_scope).is_err());
        let later = Request::new(7, 10, [7; 32], req.tiles().to_vec()).unwrap();
        assert!(reply.validate_for(&later).is_err());
        assert!(
            Response::ready(&req, vec![HeightTile::new(-3, 5, 4, vec![0; 25]).unwrap()]).is_err()
        );
        assert!(
            Response::ready(
                &req,
                vec![
                    HeightTile::new(-2, 5, 16, vec![0; 4]).unwrap(),
                    HeightTile::new(-3, 5, 4, vec![0; 25]).unwrap(),
                ]
            )
            .is_err()
        );
    }
}

#[cfg(test)]
mod scope_tests {
    use super::*;
    #[test]
    fn scope_handshake_is_fixed_size_and_nonzero() {
        assert_eq!(decode_scope_request(&scope_request(42)), Ok(42));
        assert!(decode_scope_request(&scope_request(0)).is_err());
        for scope in [None, Some([31; 32])] {
            let reply = ScopeResponse { epoch: 42, scope };
            assert_eq!(ScopeResponse::decode(&reply.encode()), Ok(reply));
            assert!(ScopeResponse::decode(&reply.encode()[..41]).is_err());
        }
        assert!(
            ScopeResponse::decode(
                &ScopeResponse {
                    epoch: 42,
                    scope: Some([0; 32])
                }
                .encode()
            )
            .is_err()
        );
    }
}
