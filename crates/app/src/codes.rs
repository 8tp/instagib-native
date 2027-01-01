//! Crosshairs as the web game passes them on: `IGX-` and a list in base64. `src/settings/codec.ts`.

use serde_json::{Value, json};

use crate::settings::{Crosshair, Shape};

const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

fn base64(bytes: &[u8]) -> String {
    let mut out = String::new();
    for three in bytes.chunks(3) {
        let bits = three.iter().fold(0u32, |n, b| n << 8 | u32::from(*b)) << (8 * (3 - three.len()));
        for i in 0..=three.len() {
            out.push(char::from(LETTERS[(bits >> (18 - 6 * i) & 63) as usize]));
        }
    }
    out
}

/// Either alphabet, with or without the signs at the end.
fn bytes(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let (mut bits, mut have) = (0u32, 0);
    for letter in text.trim_end_matches('=').bytes() {
        let letter = match letter {
            b'+' => b'-',
            b'/' => b'_',
            other => other,
        };
        bits = bits << 6 | LETTERS.iter().position(|l| *l == letter)? as u32;
        have += 6;
        if have >= 8 {
            have -= 8;
            out.push((bits >> have) as u8);
            bits &= (1 << have) - 1;
        }
    }
    Some(out)
}

impl Crosshair {
    pub fn code(&self) -> String {
        let number = |v: f64| if v.fract() == 0.0 { json!(v as i64) } else { json!(v) };
        let list = json!([
            Shape::ALL.iter().position(|s| *s == self.style),
            self.color.trim_start_matches('#'),
            number(self.size),
            number(self.thickness),
            number(self.gap),
            number(self.dot),
            u8::from(self.outline),
            number(self.outline_width),
            self.outline_color.trim_start_matches('#'),
        ]);
        format!("IGX-{}", base64(list.to_string().as_bytes()))
    }

    /// What of it makes no sense is as at first.
    pub fn from_code(code: &str) -> Option<Crosshair> {
        let code = code.trim();
        let body = code.get(..4).filter(|c| c.eq_ignore_ascii_case("IGX-")).map_or(code, |_| &code[4..]);
        let list: Vec<Value> = serde_json::from_slice(&bytes(body)?).ok()?;
        let at = |i: usize| list.get(i).unwrap_or(&Value::Null);
        let new = Crosshair::default();
        let color = |i: usize, other: &str| {
            let hex = at(i).as_str().filter(|h| h.len() == 6 && h.bytes().all(|b| b.is_ascii_hexdigit()));
            hex.map_or(other.to_owned(), |h| format!("#{h}"))
        };
        let number = |i: usize, most: f64, least: f64, other: f64| {
            at(i).as_f64().map_or(other, |v| v.round().clamp(least, most))
        };
        let yes = match at(6) {
            Value::Bool(yes) => *yes,
            other => other.as_f64().is_some_and(|n| n != 0.0),
        };
        Some(Crosshair {
            style: at(0).as_u64().and_then(|i| Shape::ALL.get(i as usize).copied()).unwrap_or_default(),
            color: color(1, &new.color),
            size: number(2, 40.0, 0.0, new.size),
            thickness: number(3, 10.0, 1.0, new.thickness),
            gap: number(4, 30.0, 0.0, new.gap),
            dot: number(5, 12.0, 0.0, new.dot),
            outline: yes,
            outline_width: number(7, 4.0, 1.0, new.outline_width),
            outline_color: color(8, &new.outline_color),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_crosshair_reads_as_in_the_web_game() {
        // btoa(JSON.stringify([0,"00ff88",6,2,4,0,1,1,"000000"])), as its settings copy it.
        let theirs = "IGX-WzAsIjAwZmY4OCIsNiwyLDQsMCwxLDEsIjAwMDAwMCJd";
        assert_eq!(Crosshair::default().code(), theirs);
        assert_eq!(Crosshair::from_code(theirs), Some(Crosshair::default()));
        let other = Crosshair { style: Shape::Circle, color: "#ff5ad1".into(), gap: 7.0, ..Crosshair::default() };
        assert_eq!(Crosshair::from_code(&other.code().replace("IGX-", " igx-")), Some(other));
        for broken in ["", "IGX-", "IGX-%%%", "IGX-e30", "é"] {
            assert_eq!(Crosshair::from_code(broken), None, "{broken}");
        }
        let wild = format!("IGX-{}", base64(br#"[9,"red",1e9,-3,null,2,true]"#));
        let read = Crosshair::from_code(&wild).unwrap();
        assert_eq!((read.style, read.color.as_str(), read.size, read.thickness), (Shape::Cross, "#00ff88", 40.0, 1.0));
        assert_eq!((read.gap, read.dot, read.outline), (4.0, 2.0, true));
    }
}
