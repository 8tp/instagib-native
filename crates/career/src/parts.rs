//! Small parts the career's pages share: what lies behind a page, waiting, coins, bars, robots, names
//! and places. The measures are those of `src/screens/side.css` and `src/kit`.

use aim_ui::prelude::*;
use ig_desk::Trouble;
use ig_items::{Loadout, count};
use ig_shell::kit::{self, CREAM, slab, symbols};
use ig_shell::{Cx, Doll, Shown};

use crate::art::{COIN, PAD, STAFF, VERIFIED};
use crate::known::known;

pub const INK: Color = Color::hex(0x241630);
/// Rows on the picture, which cannot be pressed.
pub const ROW: Color = INK.alpha(0.6);
/// From the top of a line of the big face to the feet of its letters, as a share of its size.
const RISE: f32 = 0.85;
/// How much of a list's end fades out while there is more.
const FADE: f32 = 96.0;

// --- pages

/// The room a page lies in front of, darker towards its words.
pub fn backdrop(ui: &mut Ui) {
    kit::room_behind(ui);
    ui.canvas(block().cover(), |p, size| {
        let stops = [(0.08, 0.0), (0.26, 0.28), (1.0, 0.46)].map(|(at, a)| (at, kit::SHADE.alpha(a)));
        p.gradient(size.to_rect(), Corners::SQUARE, 90.0, &stops);
    });
}

/// The three squares that hop while something is on its way.
#[track_caller]
pub fn hopping(ui: &mut Ui, size: f32, color: Color) {
    let side = 0.42 * size;
    let (calm, now) = (ui.reduced_motion(), ui.now());
    if !calm {
        ui.keep_animating();
    }
    ui.canvas(block().size(3.0 * side + 0.6 * size, side * 2.2), |p, room| {
        for i in 0..3 {
            let t = ((now - f64::from(i) * 0.12) / 0.9).rem_euclid(1.0) as f32;
            // Up in the first third of its time, down in the second.
            let up = if calm { 0.0 } else { (1.0 - (t / 0.3 - 1.0).abs()).max(0.0) };
            let up = up * up * (3.0 - 2.0 * up) * 0.45 * size;
            p.fill(rect(i as f32 * (side + 0.3 * size), (room.y - side) / 2.0 - up, side, side), color);
        }
    });
}

/// One word, and a way on.
pub fn nothing<R>(ui: &mut Ui, words: &str, more: impl FnOnce(&mut Ui) -> R) -> R {
    let mut out = None;
    col().gap(22.0).pad_y(30.0).align(Align::Start).show(ui, |ui| {
        kit::on_picture(words, kit::GROUP).show(ui);
        out = Some(more(ui));
    });
    // `show` builds its children before it returns.
    out.expect("the children were built")
}

/// Instead of a page: it is on its way, or it did not come. True: try again.
pub fn waiting(ui: &mut Ui, trouble: Option<&Trouble>) -> bool {
    let Some(trouble) = trouble else {
        block().pad_y(30.0).show(ui, |ui| hopping(ui, 34.0, CREAM));
        return false;
    };
    nothing(ui, why(trouble), |ui| slab("Try again").sym(symbols::REDO).show(ui).clicked)
}

/// Why something did not come or was not done, in a few words.
pub fn why(t: &Trouble) -> &'static str {
    match t.status {
        0 => "No connection",
        401 => "Sign in first",
        429 => "Slow down",
        _ => "That didn’t work",
    }
}

/// A column that scrolls and fades out at its end while there is more.
#[track_caller]
pub fn scroller(ui: &mut Ui, id: Id, el: El, body: impl FnOnce(&mut Ui)) {
    let s = ui.scroll_state(id);
    let left = (s.max.y - s.offset.y).clamp(0.0, FADE);
    el.id(id).scroll_y().fade_edges(0.0, 0.0, 0.0, left).show(ui, body);
}

/// One of the tabs of a page, with a count behind it unless that is 0.
pub fn tab(ui: &mut Ui, nth: usize, here: bool, sym: Option<kit::Symbol>, label: &str, n: usize) -> Response {
    let one = slab("").key(nth).chosen(here).pad(13.0).small().min_height(42.0);
    one.holding(ui, |ui, cloth| {
        if let Some(sym) = sym {
            kit::sym(ui, sym, 23.0, cloth);
        }
        line(label, kit::LABEL).color(cloth.ink).show(ui);
        if n > 0 {
            spring(ui);
            number(n, kit::TEXT).color(cloth.ink.fade(0.85)).show(ui);
        }
    })
}

/// Down the side of a page, with a count behind some. True when another one was chosen.
pub fn side_tabs<T: Copy + PartialEq>(
    ui: &mut Ui,
    wide: f32,
    value: &mut T,
    tabs: &[(T, kit::Symbol, &str, usize)],
) -> bool {
    let before = *value;
    col().gap(11.0).width(wide).show(ui, |ui| {
        let mut shoulders = kit::Shoulders::default();
        for (i, (one, sym, label, n)) in tabs.iter().enumerate() {
            let r = tab(ui, i, *one == before, Some(*sym), label, *n);
            if r.clicked {
                *value = *one;
            }
            shoulders.one(r.id, *one == before);
        }
        if let Some(to) = shoulders.lead(ui, true) {
            *value = tabs[to].0;
        }
    });
    *value != before
}

/// Words that lead somewhere, with a line under them.
#[track_caller]
pub fn link(ui: &mut Ui, words: &str) -> bool {
    let under = block().inset(0.0, Len::Auto, 0.0, 1.0).height(1.0).fill(CREAM);
    let r = row().key(words).clickable().rigid().show(ui, |ui| {
        kit::on_picture(words, kit::TEXT).show(ui);
        under.leaf(ui);
    });
    r.clicked
}

/// A key to press, `size` its letters. Larger than in the hints at the foot of a page.
pub fn cap(ui: &mut Ui, name: &str, size: f32, high: f32) {
    if kit::signs::instead(ui, kit::What::named(name), kit::SIGN * size) {
        return;
    }
    let paper = kit::cloth(kit::Tone::Paper);
    let pad = if name.len() > 1 { 0.7 * size } else { 0.0 };
    let el = row().key(name).min_width(high).height(high).pad_x(pad).center().rigid().round(5.0);
    el.fill(paper.face).show(ui, |ui| line(name, kit::words(size)).color(paper.ink).show(ui));
}

// --- numbers

/// Where copies of a word lie under it, in parts of its size, and from there the two shadows of each:
/// an edge all around. `--k-tag` of the web game, which has nine shadows; text here has two.
const EDGE: [([f32; 2], [[f32; 2]; 2]); 3] = [
    ([0.07, 0.0], [[-0.14, 0.0], [-0.07, -0.07]]),
    ([0.05, 0.06], [[-0.1, 0.0], [0.0, -0.11]]),
    ([-0.05, -0.05], [[0.0, 0.0], [0.0, 0.0]]),
];

/// Words that stand over a head. `one` shows them in this colour, with these shadows.
#[track_caller]
pub fn tagged(ui: &mut Ui, size: f32, color: Color, one: impl Fn(&mut Ui, Color, [Shadow; 2])) {
    let hard = |[x, y]: [f32; 2]| Shadow { offset: vec2(x, y) * size, ..Shadow::glow(0.0, INK) };
    block().rigid().show(ui, |ui| {
        for (i, ([x, y], more)) in EDGE.into_iter().enumerate() {
            let under = block().key(i).at(0.0, 0.0).offset(x * size, y * size);
            under.show(ui, |ui| one(ui, INK, more.map(hard)));
        }
        one(ui, color, [Shadow::glow(0.3 * size, INK.alpha(0.75)), hard([0.0, 0.09])]);
    });
}

/// The same for one line, no wider than this.
#[track_caller]
pub fn tag(ui: &mut Ui, s: &str, style: TextStyle, color: Color, widest: f32) {
    tagged(ui, style.size, color, |ui, color, [a, b]| {
        line(s, style).color(color).shadow(a).shadow(b).max_width(widest).show(ui);
    });
}

/// A number on the picture, with digits that are all as wide.
pub fn count_on_picture<T: std::fmt::Display>(value: T, style: TextStyle) -> Number<T> {
    let near = Shadow { offset: vec2(0.0, 1.0), ..Shadow::glow(2.0, INK.alpha(0.75)) };
    number(value, style).color(kit::palette().cream).shadow(Shadow::glow(18.0, INK.alpha(0.6))).shadow(near)
}

#[track_caller]
pub fn coin(ui: &mut Ui, size: f32) {
    icon(COIN, size).color(CREAM).show(ui);
}

/// Coins that come in: a plus, and the coin after it.
#[track_caller]
pub fn coins_in(ui: &mut Ui, n: u64, style: TextStyle, color: Color, bare: bool) {
    row().gap(0.3 * style.size).rigid().show(ui, |ui| {
        let words = format!("+{}", count(n));
        let words = if bare { kit::on_picture(&words, style) } else { line(&words, style) };
        words.color(color).show(ui);
        block().offset(0.0, 0.06 * style.size).show(ui, |ui| coin(ui, 1.3 * style.size));
    });
}

/// How far along, square as the web game's `k-bar`.
#[track_caller]
pub fn bar(ui: &mut Ui, el: El, at: f32) {
    ui.canvas(el, |p, size| {
        p.fill(size.to_rect(), INK.alpha(0.55));
        p.fill(rect(0.0, 0.0, size.x * at.clamp(0.0, 1.0), size.y), kit::palette().fill);
    });
}

/// A badge with a place on it: metal for the first three, a plain square from the fourth on.
pub fn place(p: &mut Painter, at: Rect, nth: usize, small: bool, over_match: bool) {
    let kind = nth.clamp(1, 4);
    let name = match (kind, over_match) {
        (1, false) => "place-1-menu",
        (2, false) => "place-2-menu",
        (3, false) => "place-3-menu",
        (_, false) => "place-4-menu",
        (1, true) => "place-1-hud",
        (2, true) => "place-2-hud",
        (3, true) => "place-3-hud",
        (_, true) => "place-4-hud",
    };
    let id = p.res.images.get(name);
    let k = at.w / 240.0;
    p.image(id, at.inset(-at.w * 0.125), Corners::SQUARE, 1.0);
    // On a grid of 240: how large the number is, and where it stands.
    let (mut tall, mut foot) = ([130.0, 122.0, 117.0, 127.0][kind - 1], [169.0, 161.0, 165.0, 165.0][kind - 1]);
    if small {
        (tall, foot) = (tall * 1.3, foot + 8.0);
    }
    if nth > 9 {
        (tall, foot) = (tall * 0.72, foot - 10.0);
    }
    let (style, end) = (kit::big(tall * k), kit::big(tall * k * 0.44));
    let word = match nth {
        _ if small => "",
        1 => "ST",
        2 => "ND",
        3 => "RD",
        _ => "TH",
    };
    let digits = nth.to_string();
    let (w, more) = (p.number_width(&digits, style), p.number_width(word, end));
    let (x, y) = (at.x + (at.w - w - more) / 2.0, at.y + foot * k);
    p.number(&digits, style, vec2(x, y - style.size * RISE), CREAM);
    p.number(word, end, vec2(x + w, y - end.size * RISE), CREAM);
}

// --- names

/// The largest size at which these words fit into `width`, from `style` down to `least` of it.
/// `src/screens/fit.ts`.
pub fn fit(ui: &mut Ui, s: &str, style: TextStyle, width: f32, least: f32) -> TextStyle {
    for step in 0..=8 {
        let k = 1.0 - (1.0 - least) * step as f32 / 8.0;
        let smaller = style.size(style.size * k);
        if step == 8 || ui.text_fits(s, smaller, width, 1) {
            return smaller;
        }
    }
    style
}

/// What the server says of a name, after it.
pub fn badges(ui: &mut Ui, staff: bool, verified: bool, pad: bool, size: f32) {
    let size = (0.7 * size).max(14.0);
    for (on, mark, size) in [(staff, STAFF, size), (verified, VERIFIED, size), (pad, PAD, 1.15 * size)] {
        if on {
            icon(mark, size).key(mark.name).color(CREAM).show(ui);
        }
    }
}

/// They aim with a gamepad.
pub fn badge_pad(ui: &mut Ui, size: f32) {
    badges(ui, false, false, true, size);
}

// --- robots

/// One of the pictures of robots there are in each colour: "head", "career/you", "career/bust".
pub fn robot(kind: &str, name: &str, looks: &Loadout) -> String {
    let known = known();
    let hex = known.skin_hex(known.skin(name, looks));
    format!("{kind}-{}", hex.trim_start_matches('#').to_lowercase())
}

/// A picture standing on the floor of a box, as high as it is or as wide as it may be.
#[track_caller]
pub fn standing(ui: &mut Ui, el: El, picture: &str, high: f32) {
    ui.canvas(el, |p, size| {
        let id = p.res.images.get(picture);
        if p.res.images.state(id) != ImageState::Ready {
            return;
        }
        let (w, h) = p.res.images.size(id);
        let wide = high * w as f32 / h.max(1) as f32;
        p.image(id, rect((size.x - wide) / 2.0, size.y - high, wide, high), Corners::SQUARE, 1.0);
    });
}

/// Somebody's robot with its feet at `foot`, `high` from there to its head. The game draws it, or a
/// picture of one in its colour stands there.
pub fn stand(ui: &mut Ui, cx: &mut Cx, name: &str, looks: &Loadout, foot: Vec2, high: f32) {
    if crate::DOLLS {
        let at = rect(foot.x - high / 2.0, foot.y - high, high, high);
        let skin = known().skin(name, looks);
        cx.dolls.push(Doll {
            at,
            what: Shown::Robot { looks: looks.clone(), skin, doing: None },
            turn: 0.0,
            near: 1.0,
        });
        return;
    }
    let wide = high * known().pictures.them;
    let el = block().at(foot.x - wide / 2.0, foot.y - high).size(wide, high);
    standing(ui, el, &robot("career/them", name, looks), high);
}
