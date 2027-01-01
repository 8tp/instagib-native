//! Discord's frames: what they are for, their length, and JSON, all little endian.

use serde_json::Value;

pub const HANDSHAKE: u32 = 0;
pub const FRAME: u32 = 1;
pub const CLOSE: u32 = 2;
pub const PING: u32 = 3;
pub const PONG: u32 = 4;

const HEAD: usize = 8;
/// Discord's own limit. A longer one is no frame at all.
pub const MOST: usize = 64 * 1024;

#[derive(Debug, PartialEq, Eq)]
pub struct Frame {
    pub op: u32,
    pub body: Vec<u8>,
}

impl Frame {
    pub fn json(op: u32, body: &Value) -> Frame {
        Frame { op, body: body.to_string().into_bytes() }
    }

    pub fn bytes(&self) -> Vec<u8> {
        let length = (self.body.len() as u32).to_le_bytes();
        [&self.op.to_le_bytes()[..], &length, &self.body].concat()
    }

    /// The first whole frame, taken off the front. An error when what comes cannot be one.
    pub fn take(from: &mut Vec<u8>) -> Result<Option<Frame>, &'static str> {
        let Some((head, rest)) = from.split_first_chunk::<HEAD>() else {
            return Ok(None);
        };
        let number = |at: usize| u32::from_le_bytes([head[at], head[at + 1], head[at + 2], head[at + 3]]);
        let (op, length) = (number(0), number(4) as usize);
        if op > PONG || length > MOST {
            return Err("that is not how Discord speaks");
        }
        let Some(body) = rest.get(..length).map(<[u8]>::to_vec) else {
            return Ok(None);
        };
        from.drain(..HEAD + length);
        Ok(Some(Frame { op, body }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn frames_come_whole_however_they_are_cut() {
        let two = [Frame::json(FRAME, &json!({"a": 1})), Frame::json(PING, &json!("狙"))];
        let bytes: Vec<u8> = two.iter().flat_map(Frame::bytes).collect();
        for step in 1..bytes.len() {
            let (mut waiting, mut got) = (Vec::new(), Vec::new());
            for part in bytes.chunks(step) {
                waiting.extend_from_slice(part);
                while let Some(frame) = Frame::take(&mut waiting).unwrap() {
                    got.push(frame);
                }
            }
            assert_eq!((&got[..], waiting.len()), (&two[..], 0), "in steps of {step}");
        }
    }

    #[test]
    fn what_is_no_frame_is_refused_from_its_head_on() {
        let head = |op: u32, length: u32| [op.to_le_bytes(), length.to_le_bytes()].concat();
        assert!(Frame::take(&mut head(FRAME, MOST as u32)).unwrap().is_none());
        assert!(Frame::take(&mut head(FRAME, MOST as u32 + 1)).is_err());
        assert!(Frame::take(&mut head(FRAME, u32::MAX)).is_err());
        assert!(Frame::take(&mut b"HTTP/1.1 400 Bad Request".to_vec()).is_err());
    }
}
