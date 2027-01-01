//! Colours as the design writes them: sRGB-encoded, straight alpha.

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Color {
    pub const TRANSPARENT: Color = Color {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 0.0,
    };
    pub const BLACK: Color = Color::hex(0x000000);
    pub const WHITE: Color = Color::hex(0xFFFFFF);

    /// `Color::hex(0xFF5A36)`
    pub const fn hex(rgb: u32) -> Color {
        Color {
            r: ((rgb >> 16) & 255) as f32 / 255.0,
            g: ((rgb >> 8) & 255) as f32 / 255.0,
            b: (rgb & 255) as f32 / 255.0,
            a: 1.0,
        }
    }
    /// How light it looks, 0 to 1, by the weights of encoded video.
    pub fn luma(self) -> f32 {
        self.r * 0.299 + self.g * 0.587 + self.b * 0.114
    }
    pub const fn alpha(self, a: f32) -> Color {
        Color { a, ..self }
    }
    pub const fn fade(self, k: f32) -> Color {
        Color {
            a: self.a * k,
            ..self
        }
    }
    /// Parses `#RGB`, `#RRGGBB` or `#RRGGBBAA`, with or without the hash.
    pub fn parse(s: &str) -> Option<Color> {
        let s = s.trim().trim_start_matches('#');
        if !s.is_ascii() {
            return None;
        }
        let byte = |i: usize| {
            u8::from_str_radix(&s[i..i + 2], 16)
                .ok()
                .map(|v| v as f32 / 255.0)
        };
        let nibble = |i: usize| {
            u8::from_str_radix(&s[i..i + 1], 16)
                .ok()
                .map(|v| v as f32 / 15.0)
        };
        match s.len() {
            3 => Some(Color {
                r: nibble(0)?,
                g: nibble(1)?,
                b: nibble(2)?,
                a: 1.0,
            }),
            6 => Some(Color {
                r: byte(0)?,
                g: byte(2)?,
                b: byte(4)?,
                a: 1.0,
            }),
            8 => Some(Color {
                r: byte(0)?,
                g: byte(2)?,
                b: byte(4)?,
                a: byte(6)?,
            }),
            _ => None,
        }
    }
    pub fn to_hex(self) -> u32 {
        let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u32;
        q(self.r) << 16 | q(self.g) << 8 | q(self.b)
    }
    /// Blends in sRGB space with premultiplied alpha, like a CSS transition.
    pub fn mix(self, o: Color, t: f32) -> Color {
        let a = self.a + (o.a - self.a) * t;
        if a <= 0.0 {
            return Color::TRANSPARENT;
        }
        let f = |x: f32, y: f32| (x * self.a + (y * o.a - x * self.a) * t) / a;
        Color {
            r: f(self.r, o.r),
            g: f(self.g, o.g),
            b: f(self.b, o.b),
            a,
        }
    }
    pub(crate) fn pack(self) -> u32 {
        let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u32;
        q(self.r) | q(self.g) << 8 | q(self.b) << 16 | q(self.a) << 24
    }
    /// Hue in degrees, saturation and value in 0..1.
    pub fn from_hsv(h: f32, s: f32, v: f32) -> Color {
        let f = |n: f32| {
            let k = (n + h / 60.0).rem_euclid(6.0);
            v - v * s * k.min(4.0 - k).clamp(0.0, 1.0)
        };
        Color {
            r: f(5.0),
            g: f(3.0),
            b: f(1.0),
            a: 1.0,
        }
    }
    pub fn to_hsv(self) -> (f32, f32, f32) {
        let max = self.r.max(self.g).max(self.b);
        let d = max - self.r.min(self.g).min(self.b);
        let h = if d <= 0.0 {
            0.0
        } else if max == self.r {
            60.0 * ((self.g - self.b) / d).rem_euclid(6.0)
        } else if max == self.g {
            60.0 * ((self.b - self.r) / d + 2.0)
        } else {
            60.0 * ((self.r - self.g) / d + 4.0)
        };
        (h, if max > 0.0 { d / max } else { 0.0 }, max)
    }
    pub(crate) fn to_array(self) -> [f32; 4] {
        [self.r, self.g, self.b, self.a]
    }
    pub(crate) fn from_array(v: [f32; 4]) -> Color {
        Color {
            r: v[0],
            g: v[1],
            b: v[2],
            a: v[3],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hsv_round_trips() {
        for rgb in [0xFF5A36, 0x111111, 0xFFFFFF, 0x8CBFB6, 0x0000FF, 0xB39BD3] {
            let (h, s, v) = Color::hex(rgb).to_hsv();
            assert_eq!(Color::from_hsv(h, s, v).to_hex(), rgb, "{rgb:06X}");
        }
    }

    #[test]
    fn parses_what_players_paste() {
        assert_eq!(Color::parse(" #ff5a36 ").map(Color::to_hex), Some(0xFF5A36));
        assert_eq!(Color::parse("fff").map(Color::to_hex), Some(0xFFFFFF));
        assert_eq!(Color::parse("#12"), None);
        assert_eq!(Color::parse("é1234"), None);
    }
}
