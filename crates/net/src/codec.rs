//! `src/game/netcodec.ts`: the two messages that come 64 times a second, in little-endian bytes.

use std::f64::consts::PI;

use crate::Id;

const STATE_F32: u8 = 1;
const STATE: u8 = 3;
/// Half as long: seats for ids, and numbers only as long as they need to be.
const STATE_SEATS: u8 = 5;
/// The top bit of its count: the time everybody can move again follows.
const RESUME: u8 = 0x80;
const UPLOAD: u8 = 4;
const COORD: f64 = 256.0;
const ANGLE: f64 = 32767.0 / PI;
/// Nobody has turned that often: an angle beyond it, or a place, is no snapshot of anything.
const MOST: f64 = 1e6;

/// Every tick since the last upload had that upload's pose: nothing moved, so nothing was sent.
pub const HOLD: u8 = 1;
pub const UPLOAD_BYTES: usize = 26;

/// A player in a snapshot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Row {
    pub id: Id,
    /// The feet.
    pub pos: [f64; 3],
    pub yaw: f64,
    pub pitch: f64,
    pub frags: u16,
    pub deaths: u16,
    /// Cannot be hit for this long.
    pub safe_ms: u16,
    pub ping: u16,
}

#[derive(Clone, Debug, PartialEq)]
pub struct State {
    /// The server's clock, in milliseconds.
    pub t: f64,
    /// Until then nobody can be hit.
    pub resume_at: f64,
    pub players: Vec<Row>,
}

/// Who has which number in this room. The names come with it, so it lives as long as they do.
#[derive(Clone, Default)]
pub struct Seats(Vec<Option<Id>>);

impl Seats {
    pub fn seat(&mut self, all: impl IntoIterator<Item = (u8, Id)>) {
        self.0.clear();
        self.more(all);
    }

    /// At the Drive-in only who is new is told.
    pub fn more(&mut self, all: impl IntoIterator<Item = (u8, Id)>) {
        self.0.resize(256, None);
        for (seat, id) in all {
            self.0[usize::from(seat)] = Some(id);
        }
    }

    fn who(&self, seat: u8) -> Option<Id> {
        *self.0.get(usize::from(seat))?
    }
}

struct Bytes<'a>(&'a [u8]);

impl Bytes<'_> {
    fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        let (head, rest) = self.0.split_first_chunk::<N>()?;
        self.0 = rest;
        Some(*head)
    }

    fn u8(&mut self) -> Option<u8> {
        self.take::<1>().map(|b| b[0])
    }

    fn u16(&mut self) -> Option<u16> {
        self.take().map(u16::from_le_bytes)
    }

    /// Seven bits a byte, the lowest first.
    fn count(&mut self) -> Option<u16> {
        let mut value = 0u32;
        for shift in [0, 7, 14] {
            let byte = self.u8()?;
            value |= u32::from(byte & 127) << shift;
            if byte < 128 {
                return Some(value.min(u16::MAX.into()) as u16);
            }
        }
        None
    }

    fn f64(&mut self) -> Option<f64> {
        self.take().map(f64::from_le_bytes).filter(|v| v.is_finite())
    }

    /// A quantised number, or the plain one of an older server.
    fn number(&mut self, scale: Option<f64>) -> Option<f64> {
        match scale {
            Some(scale) => self.take().map(|b| f64::from(i16::from_le_bytes(b)) / scale),
            None => self.take().map(|b| f64::from(f32::from_le_bytes(b))).filter(|v| v.abs() < MOST),
        }
    }
}

fn decode_seats(mut b: Bytes, seats: &Seats) -> Option<State> {
    let t = f64::from(u32::from_le_bytes(b.take()?)) + f64::from(b.u16()?) * 2f64.powi(32);
    let head = b.u8()?;
    let resume_at = if head & RESUME != 0 { b.f64()? } else { 0.0 };
    let count = head & !RESUME;
    let mut players = Vec::with_capacity(count.into());
    for _ in 0..count {
        let id = seats.who(b.u8()?);
        let mut row = Row {
            id: id.unwrap_or(Id::new(b"")?),
            pos: [b.number(Some(COORD))?, b.number(Some(COORD))?, b.number(Some(COORD))?],
            yaw: b.number(Some(ANGLE))?,
            pitch: b.number(Some(ANGLE))?,
            frags: 0,
            deaths: 0,
            safe_ms: 0,
            ping: 0,
        };
        (row.frags, row.deaths, row.safe_ms, row.ping) = (b.count()?, b.count()?, b.count()?, b.count()?);
        // Somebody whose name is still on its way.
        if id.is_some() {
            players.push(row);
        }
    }
    Some(State { t, resume_at, players })
}

/// None for anything cut short or unknown.
pub fn decode_state(bytes: &[u8], seats: &Seats) -> Option<State> {
    let mut b = Bytes(bytes);
    if bytes.first() == Some(&STATE_SEATS) {
        return decode_seats(Bytes(&bytes[1..]), seats);
    }
    let (coord, angle) = match b.u8()? {
        STATE => (Some(COORD), Some(ANGLE)),
        STATE_F32 => (None, None),
        _ => return None,
    };
    let (t, resume_at, count) = (b.f64()?, b.f64()?, b.u8()?);
    let mut players = Vec::with_capacity(count.into());
    for _ in 0..count {
        let len = b.u8()?;
        let name = b.0.get(..len.into())?;
        b.0 = &b.0[len.into()..];
        players.push(Row {
            id: Id::new(name)?,
            pos: [b.number(coord)?, b.number(coord)?, b.number(coord)?],
            yaw: b.number(angle)?,
            pitch: b.number(angle)?,
            frags: b.u16()?,
            deaths: b.u16()?,
            safe_ms: b.u16()?,
            ping: b.u16()?,
        });
    }
    Some(State { t, resume_at, players })
}

/// Where we are, and the tick of our own simulation that says so.
pub fn encode_upload(pos: [f64; 3], yaw: f64, pitch: f64, tick: u32, flags: u8) -> [u8; UPLOAD_BYTES] {
    let mut out = [0; UPLOAD_BYTES];
    out[0] = UPLOAD;
    for (i, v) in pos.into_iter().chain([yaw, pitch]).enumerate() {
        out[1 + i * 4..5 + i * 4].copy_from_slice(&(v as f32).to_le_bytes());
    }
    out[21..25].copy_from_slice(&tick.to_le_bytes());
    out[25] = flags;
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn recorded() -> Value {
        serde_json::from_str(include_str!("../tests/codec.json")).expect("the exporter writes JSON")
    }

    fn unhex(v: &Value) -> Vec<u8> {
        let s = v.as_str().unwrap();
        (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
    }

    #[test]
    fn numbers_that_no_game_has_are_refused() {
        // One player called "a", as an older server sends them.
        let with = |yaw: f32| {
            let mut bytes = [&[STATE_F32][..], &[0; 16], &[1, 1, b'a']].concat();
            for v in [1.0, 2.0, 3.0, yaw, 0.0f32] {
                bytes.extend(v.to_le_bytes());
            }
            bytes.extend([0; 8]);
            decode_state(&bytes, &Seats::default())
        };
        assert_eq!(with(700.5).unwrap().players[0].yaw, 700.5);
        for bad in [f32::MAX, -1e7, f32::NAN, f32::INFINITY] {
            assert!(with(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn reads_snapshots_like_the_web_game() {
        for case in recorded()["states"].as_array().unwrap() {
            let bytes = unhex(&case["hex"]);
            let named = case["seats"].as_array().unwrap().iter();
            let mut seats = Seats::default();
            seats.seat(
                named.map(|s| (s[0].as_u64().unwrap() as u8, Id::new(s[1].as_str().unwrap().as_bytes()).unwrap())),
            );
            let have = decode_state(&bytes, &seats).expect("a whole snapshot");
            let want = &case["is"];
            assert_eq!(have.t, want["t"].as_f64().unwrap());
            assert_eq!(have.resume_at, want["resumeAt"].as_f64().unwrap());
            let rows = want["players"].as_array().unwrap();
            assert_eq!(have.players.len(), rows.len());
            for (have, want) in have.players.iter().zip(rows) {
                let of = |name: &str| want[name].as_f64().unwrap();
                assert_eq!(have.id.as_str(), want["id"].as_str().unwrap());
                assert_eq!(have.pos, [of("x"), of("y"), of("z")]);
                assert_eq!([have.yaw, have.pitch], [of("yaw"), of("pitch")]);
                let counts = [have.frags, have.deaths, have.safe_ms, have.ping].map(f64::from);
                assert_eq!(counts, [of("frags"), of("deaths"), of("invulnMs"), of("ping")]);
            }
            // Cut anywhere, it is refused and nothing breaks.
            for cut in 0..bytes.len() {
                assert_eq!(decode_state(&bytes[..cut], &seats), None);
            }
        }
    }

    #[test]
    fn writes_uploads_like_the_web_game() {
        for case in recorded()["uploads"].as_array().unwrap() {
            let v: Vec<f64> = case["is"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
            let have = encode_upload([v[0], v[1], v[2]], v[3], v[4], v[5] as u32, v[6] as u8);
            assert_eq!(have.to_vec(), unhex(&case["hex"]));
        }
    }
}
