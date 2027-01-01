//! Small drawings: medals of achievements, emblems, the week's medals, marks beside a name. The shapes
//! of `src/ui/card/medal.tsx`, `src/ui/training/MedalDot.tsx` and `src/ui/badges.tsx`; what stands on
//! the medals comes with `content.json`.

use std::collections::HashMap;
use std::sync::OnceLock;

use aim_ui::prelude::Icon;

use crate::known::known;

const SHAPES: [&str; 4] = [
    "M20 2.5 A17.5 17.5 0 1 1 19.99 2.5Z",
    "M20 1.6 L36 10.8 V29.2 L20 38.4 L4 29.2 V10.8Z",
    "M20 1.4 L25.4 6 L32.4 5.6 L33.6 12.6 L39 17.2 L36 23.6 L36.6 30.6 L29.8 32.4 L25.4 38 L20 34.6 L14.6 38 L10.2 32.4 L3.4 30.6 L4 23.6 L1 17.2 L6.4 12.6 L7.6 5.6 L14.6 6Z",
    "M20 1 L25 7.8 L33.4 6.6 L32.2 15 L39 20 L32.2 25 L33.4 33.4 L25 32.2 L20 39 L15 32.2 L6.6 33.4 L7.8 25 L1 20 L7.8 15 L6.6 6.6 L15 7.8Z",
];
/// The metal, its light edge, and what stands on it.
const METALS: [[&str; 3]; 4] = [
    ["#dd8a4c", "#f5b27a", "#4a2114"],
    ["#bccad6", "#eff5f9", "#2c3550"],
    ["#ffcb1f", "#fff0a8", "#6a3205"],
    ["#3b2850", "#8d6fb0", "#ffd95c"],
];
/// How much higher than wide a medal is.
pub const MEDAL_HIGH: f32 = 45.0 / 42.0;

struct Drawn {
    medals: HashMap<String, [Icon; 2]>,
    emblems: HashMap<String, Icon>,
}

/// The toolkit tells icons apart by a name that lives as long as the program does.
fn icon(name: String, svg: String) -> Icon {
    Icon::new(name.leak(), svg.leak())
}

fn drawn() -> &'static Drawn {
    static ALL: OnceLock<Drawn> = OnceLock::new();
    ALL.get_or_init(|| {
        let career = &known().career;
        let on_medal = |id: &String| {
            let glyph = career.feats.get(id).and_then(|g| career.glyphs.get(g)).map_or("", String::as_str);
            let tier = known().feat(id).map_or(1, |f| f.tier);
            let got = icon(format!("medal-{id}"), medal(glyph, tier, true));
            (id.clone(), [icon(format!("medal-off-{id}"), medal(glyph, tier, false)), got])
        };
        let emblem = |(id, glyph): (&String, &String)| {
            let glyph = glyph.replace("var(--cut)", "#120c18");
            let svg = format!(r##"<svg viewBox="0 0 24 24" fill="currentColor">{glyph}</svg>"##);
            (id.clone(), icon(format!("glyph-{id}"), svg))
        };
        Drawn {
            medals: career.feats.keys().map(on_medal).collect(),
            emblems: career.glyphs.iter().map(emblem).collect(),
        }
    })
}

fn medal(glyph: &str, tier: u32, got: bool) -> String {
    let kind = (tier.clamp(1, 4) - 1) as usize;
    let (shape, [metal, edge, on]) = (SHAPES[kind], METALS[kind]);
    let place = "translate(9.2 9.2) scale(.9)";
    if !got {
        // Only a flat shape in the colour of the words beside it.
        let glyph = glyph.replace("var(--cut)", "#2b2438");
        return format!(
            r##"<svg viewBox="-1 -1 42 45" fill="currentColor"><path d="{shape}" opacity=".13"/><g transform="{place}" opacity=".38">{glyph}</g></svg>"##
        );
    }
    let glyph = glyph.replace("var(--cut)", metal).replace("currentColor", on);
    let round = r##"stroke-linecap="round""##;
    format!(
        r##"<svg viewBox="-1 -1 42 45"><path d="{shape}" transform="translate(0 3)" fill="#24142e" stroke="#24142e" stroke-width="2.2" {round}/><path d="{shape}" fill="{metal}" stroke="#24142e" stroke-width="2.2" {round}/><path d="{shape}" transform="translate(3 3) scale(.85)" fill="none" stroke="{edge}" stroke-width="1.8" {round}/><g transform="{place}" fill="{on}">{glyph}</g></svg>"##
    )
}

/// The medal of an achievement, `got` or as a hole where it will be.
pub fn medal_of(feat: &str, got: bool) -> Option<Icon> {
    Some(drawn().medals.get(feat)?[usize::from(got)])
}

/// The drawing of an emblem: "emblem.star". It has the colour it is drawn in.
pub fn emblem(id: &str) -> Option<Icon> {
    drawn().emblems.get(id.strip_prefix("emblem.")?).copied()
}

const CHEVRONS: [Icon; 4] = [
    Icon::new(
        "week-bronze",
        r##"<svg viewBox="0 0 20 20"><circle cx="10" cy="10" r="9" fill="#c07a43"/><path fill="#14151a" d="M5.5 11.6L10 8.6l4.5 3v1.8L10 10.4l-4.5 3z"/></svg>"##,
    ),
    Icon::new(
        "week-silver",
        r##"<svg viewBox="0 0 20 20"><circle cx="10" cy="10" r="9" fill="#c3cad0"/><path fill="#14151a" d="M5.5 13.1L10 10.1l4.5 3v1.8L10 11.9l-4.5 3zM5.5 9.9L10 6.9l4.5 3v1.8L10 8.7l-4.5 3z"/></svg>"##,
    ),
    Icon::new(
        "week-gold",
        r##"<svg viewBox="0 0 20 20"><circle cx="10" cy="10" r="9" fill="#ffc71f"/><path fill="#14151a" d="M5.5 14.6L10 11.6l4.5 3v1.8L10 13.4l-4.5 3zM5.5 11.4L10 8.4l4.5 3v1.8L10 10.2l-4.5 3zM5.5 8.2L10 5.2l4.5 3v1.8L10 7l-4.5 3z"/></svg>"##,
    ),
    Icon::new(
        "week-star",
        r##"<svg viewBox="0 0 20 20"><circle cx="10" cy="10" r="9" fill="#f3573a"/><path fill="#fff6e6" d="M10 3.6l1.9 4 4.4.6-3.2 3 .8 4.3L10 13.4l-3.9 2.1.8-4.3-3.2-3 4.4-.6z"/></svg>"##,
    ),
];

/// A medal of the week, 1 to 4.
pub fn week_medal(medal: usize) -> Option<Icon> {
    CHEVRONS.get(medal.checked_sub(1)?).copied()
}

/// `public/ui/coin.svg`, its ellipses written as curves.
pub const COIN: Icon = Icon::new(
    "career-coin",
    r##"<svg viewBox="0 0 286 300"><g transform="rotate(-12 143 150)"><path d="M11 150a131 139 0 1 0 262 0a131 139 0 1 0 -262 0z" fill="#cf8f0c" stroke="#241630" stroke-width="13"/><path d="M16 150a121 138.5 0 1 0 242 0a121 138.5 0 1 0 -242 0z" fill="#f5b91f"/><path d="M38 152a93 106 0 1 0 186 0a93 106 0 1 0 -186 0z" fill="#e09800"/></g><path d="M146 58 58 166l49 11-6 74 94-109-52-10Z" fill="#fbf0dc"/></svg>"##,
);

pub const STAFF: Icon = Icon::new(
    "career-staff",
    r##"<svg viewBox="0 0 24 24"><path d="M2.6 8.4l4 3.3L12 4.6l5.4 7.1 4-3.3-1.7 10H4.3z" fill="#ffcf3f" stroke="#7a5a10" stroke-width="1.1"/><circle cx="2.6" cy="8.4" r="1.4" fill="#ffe79a"/><circle cx="21.4" cy="8.4" r="1.4" fill="#ffe79a"/><circle cx="12" cy="4.6" r="1.5" fill="#ffe79a"/></svg>"##,
);
pub const VERIFIED: Icon = Icon::new(
    "career-verified",
    r##"<svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="11" fill="#3b9eff"/><path d="M6.5 12.5l3.4 3.4L17.6 8.4" fill="none" stroke="#fff" stroke-width="2.5" stroke-linecap="round"/></svg>"##,
);
/// A rank, all of it in the colour of that.
pub const RANK: Icon = Icon::new(
    "career-rank",
    r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M13 10.500 24 18v6.500L13 17 2 24.500V18z"/><path d="M13 1.500 24 9v6.500L13 8 2 15.500V9z"/></svg>"##,
);
/// Its two halves, where they have different colours: the upper one first.
pub const RANK_HALVES: [Icon; 2] = [
    Icon::new(
        "career-rank-top",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M13 1.500 24 9v6.500L13 8 2 15.500V9z"/></svg>"##,
    ),
    Icon::new(
        "career-rank-low",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M13 10.500 24 18v6.500L13 17 2 24.500V18z"/></svg>"##,
    ),
];
/// Aims with a controller: `src/ui/pad-mark.ts`.
pub const PAD: Icon = Icon::new(
    "career-pad",
    r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill-rule="evenodd" d="M7 4.500h12c3 0 4.600 1.600 5.100 4.600l1.500 9.600c.6 3.700-3.700 5.300-5.800 2.500L17 17.500H9l-2.800 3.700C4.100 24-.2 22.400.4 18.700L1.900 9.100C2.400 6.100 4 4.500 7 4.500zM7 7.300v2.200H4.800v2.700H7v2.200h2.700v-2.200h2.200V9.500H9.700V7.300zM18.300 8.200a2.700 2.700 0 1 0 0 5.400a2.700 2.700 0 1 0 0-5.400z"/></svg>"##,
);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_achievement_has_its_medal_and_every_emblem_its_drawing() {
        assert!(medal_of("first_frag", true).unwrap().svg.contains("#dd8a4c"));
        let career = &known().career;
        for (feat, glyph) in &career.feats {
            assert!(career.glyphs.contains_key(glyph), "{feat} has nothing on it");
            for got in [false, true] {
                let svg = medal_of(feat, got).unwrap().svg;
                // What the toolkit cannot draw.
                assert!(!svg.contains("var(") && !svg.contains("<ellipse"), "{feat}: {svg}");
            }
        }
        for item in ig_items::all().in_slot(ig_items::Slot::Emblem).filter(|i| !i.id.ends_with(".none")) {
            assert!(emblem(&item.id).is_some(), "{}", item.id);
        }
        assert!(week_medal(0).is_none() && week_medal(4).is_some());
    }
}
