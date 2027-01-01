//! What the settings say about the walls of a map: `src/game/world/{flat-sets,style,sky}.ts`.

use ig_pack::{Map, Rgb};

/// How a map is drawn. It may change at any time and builds nothing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WallLook {
    /// As it is painted, times this tint, in light; and how much of its pictures shines by itself, where
    /// 1 is as much as falls on them on a bright map.
    Painted {
        tint: Rgb,
        shine: f32,
    },
    Flat(FlatLook),
}

/// A map in flat colours: no pictures, no lamps, one colour for what one stands on, one for walls, one
/// for what is over one, one for edges. What stays of the painted map is its light, in grey.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlatLook {
    /// Of walls, floors, ceilings, edges, and the sides of what one can climb: by [`ig_pack::Face`].
    /// Colours of the screen, 0 to 1.
    pub colors: [Rgb; 5],
    /// How much of the light is left, 0 to 1. Without any a surface has exactly its colour.
    pub light: f32,
}

impl Default for WallLook {
    fn default() -> WallLook {
        WallLook::Painted { tint: [1.0; 3], shine: 0.0 }
    }
}

impl WallLook {
    /// "Tint", a colour of the screen, and "Brightness", 0 to 1, of the settings.
    pub fn painted(tint: Rgb, bright: f32) -> WallLook {
        WallLook::Painted { tint: linear(tint), shine: bright * 1.6 }
    }

    /// How light it is behind most beams, 0 to 1: a light one needs a dark edge there. Painted maps are
    /// never that light all over.
    pub fn behind_beams(&self) -> f32 {
        let WallLook::Flat(f) = self else { return 0.0 };
        let light = (luma(f.colors[0]) + luma(f.colors[2])) / 2.0;
        ((light - 0.45) / 0.3).clamp(0.0, 1.0)
    }
}

pub fn luma([r, g, b]: Rgb) -> f32 {
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

/// A colour of the screen in light.
pub fn linear(c: Rgb) -> Rgb {
    c.map(|v| if v <= 0.04045 { v * 0.077_399_38 } else { (v * 0.947_867_3 + 0.052_132_7).powf(2.4) })
}

/// The light that the film curve turns into this colour of the screen: `displayToScene`, and `unmapped`
/// in sky.wgsl.
pub fn to_scene(color: Rgb, exposure: f32) -> Rgb {
    let times = |m: [[f32; 3]; 3], v: Rgb| m.map(|row| row[0] * v[0] + row[1] * v[1] + row[2] * v[2]);
    let from_screen = [[0.643038, 0.311187, 0.045775], [0.059269, 0.931436, 0.009295], [0.005962, 0.063929, 0.930118]];
    let to_light =
        [[1.764741, -0.675778, -0.088963], [-0.147028, 1.160252, -0.013224], [-0.036337, -0.162436, 1.198773]];
    let curved = times(from_screen, linear(color.map(|v| v.min(0.9)))).map(|y| {
        let y = y.clamp(0.0, 0.999);
        let (a, b, c) = (1.0 - 0.983_729 * y, 0.024_578_6 - 0.432_951 * y, -(0.000_090_537 + 0.238_081 * y));
        (-b + (b * b - 4.0 * a * c).max(0.0).sqrt()) / (2.0 * a)
    });
    times(to_light, curved).map(|v| v.max(0.0) * (0.6 / exposure))
}

/// The moving lights as the cheapest wall takes them: `lowLighting` in `low-material.ts`.
#[derive(Clone, Copy, Debug)]
pub struct WallLight {
    pub sun_dir: [f32; 3],
    pub sun: Rgb,
    /// From above and from below.
    pub sky: Rgb,
    pub ground: Rgb,
    /// What the studio comes to on a matt wall.
    pub studio: f32,
}

impl WallLight {
    pub fn of(map: &Map) -> WallLight {
        use std::f32::consts::FRAC_1_PI;
        let (light, share) = (&map.light, &map.shading);
        let [fill, sun] = [(&light.fill, share.fill * 0.25), (&light.sun, share.sun)]
            .map(|(lamp, k)| lamp.color.map(|v| v * lamp.intensity * k * FRAC_1_PI));
        let hemi = light.hemi.intensity * share.hemi * FRAC_1_PI;
        let from = |c: Rgb| std::array::from_fn(|i| c[i] * hemi + fill[i]);
        WallLight {
            sun_dir: crate::math::unit(light.sun.dir),
            sun,
            sky: from(light.hemi.sky),
            ground: from(light.hemi.ground),
            studio: light.env * share.ibl * 0.45,
        }
    }
}
