//! The Controller tab: a controller with a street for a screen, how its sticks feel, what is on which button,
//! vibration and gyro. `src/screens/settings-pad.tsx` of the web game. All of it is about the kind that is in
//! the hands: each has a setup of its own.

mod console;
mod curve;
mod street;
mod tryout;

use aim_ui::prelude::*;
use ig_pads::glyphs::{Sign, Way as Lit, word};
use ig_pads::setup::{DEAD_MOVE, GYRO, TRIGGER};
use ig_pads::stick::{DEAD, EDGE, EDGE_RISE, EDGE_WAIT, FULL, Limit, StickLook, TILT, TURN, ZOOM};
use ig_pads::{Button, Controllers, Does, Family, GyroWhen, Hands, Laid, Model, Setup, Symbols, signs};

use self::console::{Console, H, Hand, W};
use self::street::Street;
use self::tryout::Tryout;
use super::rows::{Slide, cloths, list, named, pick, slide, switch, switch_in, way};
use super::{Book, Col, Pass, Want, codes, columns, list_id, live, percent, small};
use crate::kit::{self, Tone, slab};
use crate::settings::Settings;

/// What both sticks and the triggers do in this frame, and what the game makes of it.
pub struct Feel {
    pub setup: Setup,
    /// The mouse on the right stick.
    pub thumb: Option<[f64; 2]>,
    /// The left and the right one, where they rest taken off, and that.
    pub sticks: [[f64; 2]; 2],
    pub rest: [[f64; 2]; 2],
    pub pulls: [f64; 2],
    buttons: u32,
    /// How far the right stick is pushed.
    pub far: f64,
    /// Degrees a second, the way it is pushed, and as if it was pushed sideways.
    pub speed: f64,
    pub sideways: f64,
    looks: [StickLook; 2],
}

impl Default for Feel {
    fn default() -> Feel {
        Feel {
            setup: Setup::DEFAULT,
            thumb: None,
            sticks: [[0.0; 2]; 2],
            rest: [[0.0; 2]; 2],
            pulls: [0.0; 2],
            buttons: 0,
            far: 0.0,
            speed: 0.0,
            sideways: 0.0,
            looks: [StickLook::default(); 2],
        }
    }
}

impl Feel {
    /// Which buttons are pressed: a trigger as soon as it fires.
    pub fn down(&self, s: &Setup) -> u32 {
        let triggers = [(Button::Lt, self.pulls[0]), (Button::Rt, self.pulls[1])];
        triggers.iter().fold(
            self.buttons,
            |all, (b, pull)| {
                if *pull >= s.trigger { all | b.bit() } else { all & !b.bit() }
            },
        )
    }

    fn sense(&mut self, hand: &Hand, s: &Setup, dt: f64) {
        self.setup = *s;
        let now = hand.reading.unwrap_or_default();
        (self.sticks, self.rest, self.pulls, self.buttons) = (now.sticks, now.rest, now.pulls, now.down);
        if let Some(thumb) = self.thumb {
            self.sticks[1] = thumb;
        }
        let [x, y] = self.sticks[1];
        self.far = x.hypot(y).min(1.0);
        if dt > 0.0 {
            let [right, down] = self.looks[0].step(x, y, &s.stick, 0.0, dt);
            let [flat, _] = self.looks[1].step(x.hypot(y), 0.0, &s.stick, 0.0, dt);
            (self.speed, self.sideways) = ((right.hypot(down) / dt).to_degrees(), (flat / dt).to_degrees());
        }
    }
}

/// What lasts while the tab is open.
#[derive(Default)]
struct Spot {
    feel: Feel,
    console: Console,
    game: Tryout,
    street: Street,
    hands: Hands,
    /// When it was drawn last, and when somebody was hit.
    last: f64,
    hit: Option<f64>,
    /// The button that waits for a press, and until when.
    asks: Option<(Does, usize, f64)>,
    /// What moved when a button was given away, and until when that is said.
    moved: Option<(String, f64)>,
}

fn spot_id() -> Id {
    Id::global("controller tab")
}

fn setup(b: &Book, s: &Settings) -> (ig_pads::Kind, Setup) {
    let kind = b.around.pads.as_ref().map_or_else(|| Setup::last(&s.pad), |p| p.kind());
    let mut own = Setup::of(&s.pad, kind);
    if let Some(make) = b.around.pads.as_ref().and_then(|p| p.make()) {
        own.gyro &= make.gyro;
    }
    (kind, own)
}

fn hand(b: &Book, s: &Setup) -> Hand {
    let pads = b.around.pads.as_deref();
    let make = pads.and_then(Controllers::make);
    let family = match s.symbols {
        Symbols::Auto => make.map_or(Family::Xbox, |m| m.family),
        Symbols::Xbox => Family::Xbox,
        Symbols::PlayStation => Family::PlayStation,
        Symbols::Nintendo => Family::Nintendo,
    };
    Hand { family, model: make.map_or(Model::Plain, |m| m.model), reading: pads.and_then(Controllers::reading) }
}

/// Changes the setup of the kind in the hands, and the one that is used at once.
fn change<R>(b: &mut Book, s: &mut Settings, f: impl FnOnce(&mut Book, &mut Setup) -> R) -> R {
    let (kind, before) = setup(b, s);
    let mut now = before;
    let out = f(b, &mut now);
    if now != before {
        s.pad = Setup::save(&s.pad, kind, Some(&now));
        if let Some(pads) = &mut b.around.pads {
            pads.set(&s.pad);
        }
    }
    out
}

// --- the page

/// The controller and the curve stay as long as there are sliders beside them, which go by under the
/// controller. Then they leave, too.
pub fn page(ui: &mut Ui, b: &mut Book, s: &mut Settings) {
    let wide = (ui.window().x - 2.0 * kit::room(ui).edge - 252.0).max(300.0);
    let (shown, half) = (wide.min(W), (wide - 68.0) / 2.0);
    // From the top of the page to where the rows begin.
    let under = TOP + H * shown / W + 4.0;
    let feels = Id::global("controller feel");
    // It is drawn over the list, and after it.
    ig_pads::place::control(spot_id().child("drawn"));
    let gone = ui.scroll_state(list_id()).offset.y;
    let long = ui.rect_of(feels).map_or(f32::MAX, |r| r.h);
    let up = (long - gone).min(0.0);
    let edge = (under + up).max(0.0);
    block().inset(0.0, edge, 0.0, 0.0).fade_edges(0.0, 14.0, 0.0, 34.0).show(ui, |ui| {
        // The list itself does not move, only the edge it comes out under.
        let list = col().id(list_id()).inset(0.0, -edge, 0.0, 0.0).scroll_y();
        list.pads(16.0, under + 14.0, 16.0, 60.0).show(ui, |ui| {
            b.pass = Pass::Draw(Col::Both);
            change(b, s, |b, s| {
                let el = row().id(feels).gap(68.0).min_height(curve::height(half) + 14.0);
                el.rigid().align(Align::Start).show(ui, |ui| {
                    block().width(half).rigid().leaf(ui);
                    col().expand(1.0).pads(0.0, 12.0, 0.0, 0.0).show(ui, |ui| feel_rows(ui, b, s));
                });
            });
            block().height(26.0).rigid().leaf(ui);
            columns(ui, [516.0, 516.0], 68.0, |ui, at| {
                b.pass = Pass::Draw(at);
                rest(ui, b, s);
            });
        });
        super::goes_on(ui, list_id());
    });
    let y = under + 28.0 + (long - curve::height(half) - 14.0 - gone).min(0.0);
    if y > -curve::height(half) {
        let over = block().inset(0.0, edge, 0.0, 0.0).fade_edges(0.0, 14.0, 0.0, 0.0);
        let inner = move |ui: &mut Ui, f: &mut dyn FnMut(&mut Ui)| _ = block().at(16.0, y - edge).show(ui, f);
        // Only as large as the curve: what is beside it belongs to the list.
        over.width(half + 32.0).show(ui, |ui| inner(ui, &mut |ui| change(b, s, |_, s| curve_of(ui, half, s))));
    }
    let drawn = block().cover().clip().height(under.max(1.0));
    drawn.show(ui, |ui| {
        block().at(16.0 + (wide - shown) / 2.0, TOP + up).show(ui, |ui| change(b, s, |b, s| picture(ui, b, s, shown)));
    });
}

/// From the top of the page to the drawn controller.
const TOP: f32 = 24.0;

/// For the search, and for the two columns under the curve.
pub fn view(ui: &mut Ui, b: &mut Book, s: &mut Settings) {
    b.row(ui, "pad-picture", "buttons layout test try sticks triggers controller", |ui, b| {
        change(b, s, |b, s| picture(ui, b, s, 500.0));
    });
    b.row(ui, "pad-curve", "curve response fine linear classic exponential dynamic", |ui, b| {
        change(b, s, |_, s| curve_of(ui, 500.0, s));
    });
    change(b, s, |b, s| feel_rows(ui, b, s));
    rest(ui, b, s);
}

const WORDS: &str = "controller pad gamepad xbox playstation switch dualsense";

fn curve_of(ui: &mut Ui, wide: f32, s: &mut Setup) {
    let id = spot_id();
    let feel = std::mem::take(&mut ui.memory::<Spot>(id).feel);
    curve::view(ui, id.child("curve"), wide, &feel, s);
    ui.memory::<Spot>(id).feel = feel;
}

/// The controller with the street on its screen.
fn picture(ui: &mut Ui, b: &mut Book, s: &mut Setup, wide: f32) {
    let id = spot_id();
    let mut spot = std::mem::take(ui.memory::<Spot>(id));
    // A page may be built twice in a frame. The second time nothing has happened since.
    let dt = (ui.now() - spot.last).clamp(0.0, 0.05);
    spot.last = ui.now();
    let hand = hand(b, s);
    spot.feel.sense(&hand, s, dt);
    let (there, thumb) = (hand.reading.is_some(), spot.feel.thumb);
    if (there || thumb.is_some()) && dt > 0.0 {
        let pads = b.around.pads.as_deref().filter(|_| there);
        let thumb = thumb.map(|t| (t, &s.stick));
        spot.game.step(dt, pads.map(|p| (p, &mut spot.hands)), thumb);
    }
    for hit in std::mem::take(&mut spot.game.fired) {
        spot.street.fired(hit);
        if hit.is_some() {
            spot.hit = Some(ui.now());
        }
        b.wants.push(Want::Tried(hit.is_some()));
    }
    let settings = b.look.clone();
    block().size(wide, H * wide / W).show(ui, |ui| {
        spot.console.view(ui, id.child("drawn"), wide, &hand, &mut spot.feel, s);
        let high = H * wide / W;
        let screen = block().at(wide * 0.289, high * 0.198).size(wide * 0.422, high * 0.6875).round(6.0).clip();
        screen.fill(Color::hex(0x2A1A36)).inert().show(ui, |ui| {
            // A small screen shows the middle of the large one, or nothing in it could be aimed at.
            let fov = [settings.fov, settings.zoom_fov].map(|v| v * 0.62);
            spot.street.draw(ui, &spot.game, fov, dt as f32);
            let small = (wide * 0.422 / ui.window().x.max(1.0)).max(0.55);
            let since = spot.hit.map_or(9.0, |at| (ui.now() - at) as f32);
            ui.canvas(block().cover(), |p, size| {
                let middle = size.to_rect().center().round();
                live::aim(p, middle, small, &settings.crosshair);
                live::hit_now(p, middle, small, since, &settings);
            });
            spot.console.words(ui, &hand, s);
        });
    });
    if let Some(pads) = &mut b.around.pads {
        // The right stick turns the street here. With the frame on the drawing the left one is tried, too.
        let on = ui.focused() == Some(id.child("drawn"));
        pads.sticks_are_busy(on, true);
    }
    if there || thumb.is_some() || spot.street.moves() {
        ui.keep_animating();
    }
    *ui.memory::<Spot>(id) = spot;
}

fn speed(v: f64) -> String {
    format!("{v:.0}°/s")
}

fn seconds(v: f64) -> String {
    format!("{v:.2} s")
}

fn feel_rows(ui: &mut Ui, b: &mut Book, s: &mut Setup) {
    let new = Setup::DEFAULT;
    let (n, gyro) = (new.stick, s.gyro);
    let model = b.around.pads.as_ref().and_then(|p| p.make()).map_or(Model::Plain, |m| m.model);
    let found = !b.here();
    let mut one = |ui: &mut Ui, id, name, words: &str, l: Limit, first, show: fn(f64) -> String, value: &mut f64| {
        b.row(ui, id, &format!("{name} {words} {WORDS}"), |ui, _| {
            let mut row: Slide = slide(name, way(l.least, l.most, l.step), first).show(show);
            row.one_line = !found;
            row.draw(ui, value);
        });
    };
    let t = &mut s.stick;
    one(ui, "pad-turn", "Turning", "look speed sensitivity sideways", TURN, n.turn, speed, &mut t.turn);
    one(ui, "pad-tilt", "Looking up and down", "look speed sensitivity vertical", TILT, n.tilt, speed, &mut t.tilt);
    one(ui, "pad-edge", "Edge boost", "extra turn speed acceleration", EDGE, n.edge, speed, &mut t.edge);
    if t.edge > 0.0 {
        one(ui, "pad-wait", "Edge delay", "extra turn boost wait", EDGE_WAIT, n.edge_wait, seconds, &mut t.edge_wait);
        one(
            ui,
            "pad-rise",
            "Edge ramp",
            "extra turn boost rise time",
            EDGE_RISE,
            n.edge_rise,
            seconds,
            &mut t.edge_rise,
        );
    }
    one(ui, "pad-zoom", "Zoomed in", "ads while zoom sensitivity slower", ZOOM, n.zoom, percent, &mut t.zoom);
    one(ui, "pad-dead", "Look dead zone", "deadzone drift right stick", DEAD, n.dead, percent, &mut t.dead);
    one(
        ui,
        "pad-full",
        "Full speed at",
        "outer deadzone threshold max right stick",
        FULL,
        n.full,
        percent,
        &mut t.full,
    );
    one(
        ui,
        "pad-dead-move",
        "Move dead zone",
        "deadzone drift left stick",
        DEAD_MOVE,
        new.dead_move,
        percent,
        &mut s.dead_move,
    );
    if model != Model::Switch2 {
        one(
            ui,
            "pad-trigger",
            "Triggers fire at",
            "trigger point depth hair",
            TRIGGER,
            new.trigger,
            percent,
            &mut s.trigger,
        );
    }
    b.row(ui, "pad-invert", &format!("flip up and down invert inverted y axis {WORDS}"), |ui, _| {
        switch_in(ui, named("Flip up and down").low(), &mut s.stick.invert, n.invert);
    });
    b.row(ui, "pad-assist", &format!("aim assist slow pull sticky magnet {WORDS}"), |ui, _| {
        let note = if gyro { "Off with gyro" } else { "Off in ranked and drills" };
        switch_in(ui, named("Aim assist").note(note).low(), &mut s.stick.assist, n.assist);
    });
}

fn rest(ui: &mut Ui, b: &mut Book, s: &mut Settings) {
    change(b, s, |b, s| {
        b.group(ui, Col::Left, "Gyro", |ui, b| gyro(ui, b, s));
        b.group(ui, Col::Left, "Controller", |ui, b| more(ui, b, s));
        b.group(ui, Col::Right, "Buttons", |ui, b| buttons(ui, b, s));
    });
}

fn gyro(ui: &mut Ui, b: &mut Book, s: &mut Setup) {
    let new = Setup::DEFAULT;
    let make = b.around.pads.as_ref().and_then(|p| p.make());
    let can = make.is_some_and(|m| m.gyro);
    b.row(ui, "pad-gyro", &format!("gyro aim motion sensor tilt splatoon {WORDS}"), |ui, _| {
        let note = match make {
            None => "Press a button on it first",
            Some(m) if !m.gyro => "Not with this controller",
            _ => "Turn the controller, aim with it",
        };
        switch(ui, "Gyro aim", note, &mut s.gyro, new.gyro, !can);
    });
    if !s.gyro {
        return;
    }
    b.row(ui, "pad-gyro-when", &format!("gyro when always zoom hold {WORDS}"), |ui, _| {
        let all = [(GyroWhen::Always, "Always"), (GyroWhen::Zoom, "Zoomed"), (GyroWhen::Hold, "Held")];
        pick(ui, named("When"), &mut s.gyro_when, new.gyro_when, &all);
    });
    let (limit, show) = (way(GYRO.least, GYRO.most, GYRO.step), |v: f64| format!("{v:.1}x"));
    b.row(ui, "pad-gyro-turn", &format!("gyro sideways speed {WORDS}"), |ui, _| {
        let note = format!("Turn it 10°, look {:.0}°", s.gyro_turn * 10.0);
        slide("Sideways", limit, new.gyro_turn).show(show).note(&note).draw(ui, &mut s.gyro_turn);
    });
    b.row(ui, "pad-gyro-tilt", &format!("gyro up and down speed {WORDS}"), |ui, _| {
        slide("Up and down", limit, new.gyro_tilt).show(show).draw(ui, &mut s.gyro_tilt);
    });
    b.row(ui, "pad-calibrate", &format!("gyro calibrate drift {WORDS}"), |ui, b| {
        let Some(pads) = &mut b.around.pads else { return };
        named("Drifts?").show(ui, |ui| {
            let words = match pads.laid() {
                Laid::No => "Calibrate",
                Laid::Waits => "Lay it down",
                Laid::Done => "Done",
                Laid::Moved => "It moved. Again",
            };
            if small(words).key("calibrate").busy(pads.laid() == Laid::Waits).show(ui).clicked {
                pads.calibrate();
            }
        });
    });
}

fn more(ui: &mut Ui, b: &mut Book, s: &mut Setup) {
    let new = Setup::DEFAULT;
    b.row(ui, "pad-rumble", &format!("vibration rumble haptics shake {WORDS}"), |ui, _| {
        switch(ui, "Vibration", "", &mut s.rumble, new.rumble, false);
    });
    b.row(ui, "pad-symbols", &format!("button symbols letters shapes {WORDS}"), |ui, _| {
        let all = [
            (Symbols::Auto, "Automatic"),
            (Symbols::Xbox, "Xbox"),
            (Symbols::PlayStation, "PlayStation"),
            (Symbols::Nintendo, "Switch"),
        ];
        list(ui, named("Symbols"), &mut s.symbols, new.symbols, &all);
    });
    b.row(ui, "pad-code", &format!("code share copy paste import export {WORDS}"), |ui, _| {
        let code = s.code();
        codes::codes(
            ui,
            30.0,
            || code,
            |text| {
                let Some(got) = Setup::from_code(text) else { return false };
                // What this controller can do is not somebody else's.
                *s = Setup { gyro: s.gyro, backs: s.backs, ..got };
                true
            },
        );
    });
}

// --- the buttons

fn buttons(ui: &mut Ui, b: &mut Book, s: &mut Setup) {
    let id = spot_id();
    let (now, hand) = (ui.now(), hand(b, s));
    let whose = (hand.family, hand.model);
    // The button somebody was asked for.
    if let Some((does, slot, until)) = ui.memory::<Spot>(id).asks {
        let mut pads = b.around.pads.as_deref_mut();
        let got = pads.as_mut().and_then(|p| p.asked());
        // It waits no longer, or somebody was on another page since.
        let over = now > until || ui.shortcut(NamedKey::Escape) || !pads.is_some_and(|p| p.asks());
        if got.is_some() || over {
            ui.memory::<Spot>(id).asks = None;
            if let Some(pads) = &mut b.around.pads {
                pads.ask(None);
            }
        } else {
            ui.wake_at(until);
        }
        // The computer keeps the home button.
        if let Some(button) = got.filter(|b| *b != Button::Home) {
            let moved = s.binds.bind(does, slot, Some(button));
            let said = moved.map(|m| {
                let left: Vec<&str> = s.binds.of(m).into_iter().flatten().map(|b| word(whose.0, whose.1, b)).collect();
                match left.is_empty() {
                    true => format!("{} has no button now", m.short()),
                    false => format!("{} is on {} now", m.short(), left.join(" and ")),
                }
            });
            ui.memory::<Spot>(id).moved = said.map(|words| (words, now + 2.6));
            ui.cue(Cue::Saved);
        }
    }
    for does in Does::ALL {
        let label = if does == Does::Gyro && s.gyro_when == GyroWhen::Hold { "Gyro, held" } else { does.label() };
        b.row(ui, does.name(), &format!("{label} button bind {WORDS}"), |ui, b| {
            let first = Setup::DEFAULT.binds.of(does);
            let own = s.binds.of(does);
            let reset = named(label).low().changed(own != first).show(ui, |ui| {
                for (slot, button) in own.into_iter().enumerate() {
                    bind_key(ui, b, (does, slot), button, whose);
                }
            });
            if reset {
                for (slot, button) in first.into_iter().enumerate() {
                    s.binds.bind(does, slot, button);
                }
            }
        });
    }
    if let Some((words, until)) = ui.memory::<Spot>(id).moved.clone() {
        if now < until {
            said(ui, &words);
            ui.wake_at(until);
        } else {
            ui.memory::<Spot>(id).moved = None;
        }
    }
}

/// A line at the top for a moment.
fn said(ui: &mut Ui, words: &str) {
    ui.float("controller says", Level::Toast, Place::Window, false, |ui| {
        row().inset(0.0, 18.0, 0.0, Len::Auto).justify(Justify::Center).inert().show(ui, |ui| {
            let el = row().pads(16.0, 9.0, 16.0, 10.0).round(5.0).fill(cloths().ink);
            el.show(ui, |ui| _ = line(words, kit::LABEL).color(kit::palette().cream).show(ui));
        });
    });
}

fn bind_key(ui: &mut Ui, b: &mut Book, (does, slot): (Does, usize), button: Option<Button>, whose: (Family, Model)) {
    let id = spot_id();
    let asks = ui.memory::<Spot>(id).asks.is_some_and(|a| (a.0, a.1) == (does, slot));
    let tone = if asks { Tone::Yellow } else { Tone::Plum };
    let own = ui.id(("bind", does as u32, slot));
    ig_pads::place::aside(own);
    let one = slab("").with(|e| e.id(own)).small().center().tone(tone).pad(0.0).min_height(34.0).width(96.0);
    let r = one.holding(ui, |ui, cloth| match (asks, button) {
        (true, _) => _ = line("Press it", kit::CONTROL).color(cloth.ink).show(ui),
        (_, Some(button)) => signs::button(ui, Sign::Button(button), whose, 29.0, Lit::default()),
        _ => _ = line(if slot == 1 { "+" } else { "None" }, kit::CONTROL).color(cloth.ink).show(ui),
    });
    if !r.clicked {
        return;
    }
    let now = ui.now();
    let spot = ui.memory::<Spot>(id);
    match b.around.pads.as_deref_mut().filter(|p| p.make().is_some()) {
        Some(pads) => {
            spot.asks = (!asks).then_some((does, slot, now + 6.0));
            pads.ask((!asks).then_some(6.0));
        }
        None => spot.moved = Some(("Press a button on your controller first".into(), now + 2.6)),
    }
}
