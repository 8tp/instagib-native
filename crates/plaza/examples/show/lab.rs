//! The Drive-in's pages without a window and without a server: somebody who presses, and a street that
//! answers. For the pictures of this example and for the crate's tests.
#![allow(dead_code)]

use aim_ui::input::{Code, Event, Key, KeyPress, MouseButton, NamedKey};
use aim_ui::prelude::*;
use aim_ui::{Options, Ui};
use ig_desk::Desk;
use ig_plaza::Plaza;
use ig_shell::pictures::Pictures;
use ig_shell::{Ask, Cx, Doll, Keep, Lobby, Page, Pages, kit};
use serde_json::Value;

use super::street::Street;

pub struct Lab {
    pub plaza: Plaza,
    pub street: Street,
    pub desk: Desk,
    pub keep: Keep,
    lobby: Lobby,
    pub ui: Ui,
    /// Some: everything is painted, too.
    pub pictures: Option<Pictures>,
    pub now: f64,
    pub calm: bool,
    pub fine: bool,
    asks: Vec<Ask>,
    pub dolls: Vec<Doll>,
    /// When, what, and its detail.
    pub sounds: Vec<(f64, &'static str, f32)>,
    /// What was said to somebody in words, and the pages that were opened.
    pub told: Vec<String>,
    pub opened: Vec<Page>,
    /// The list of who is there instead.
    pub list: bool,
    /// Behind everything there is a picture of this name.
    pub ground: bool,
}

impl Lab {
    pub fn new(street: Street, (w, h): (u32, u32)) -> Lab {
        let mut ui = Ui::new(Options { system_fonts: false });
        ui.set_theme(kit::theme());
        ui.set_window(w, h, kit::scale(w, h));
        // From now on it notes where its words stand.
        ui.written();
        let plaza = Plaza::default();
        {
            let mut inside = plaza.inside();
            inside.me = "you".into();
            inside.corner.know("you");
            inside.cars.know("you");
            inside.playing = true;
        }
        let desk = Desk::pretend(street.api());
        let mut lab = Lab {
            plaza,
            desk,
            street,
            keep: Keep(None),
            lobby: Lobby::default(),
            ui,
            pictures: None,
            now: 100.0,
            calm: false,
            fine: true,
            asks: Vec::new(),
            dolls: Vec::new(),
            sounds: Vec::new(),
            told: Vec::new(),
            opened: Vec::new(),
            list: false,
            ground: false,
        };
        for message in lab.street.joined() {
            lab.hear(&message);
        }
        lab
    }

    pub fn with(&mut self, f: impl FnOnce(&mut Plaza, &mut Cx)) {
        let mut dolls = Vec::new();
        let mut cx = Cx {
            desk: &mut self.desk,
            asks: &mut self.asks,
            dolls: &mut dolls,
            keep: &self.keep,
            now: self.now,
            clock: self.street.clock,
            calm: self.calm,
            fine: self.fine,
            online: true,
            name: "biscuit",
            lobby: &self.lobby,
        };
        f(&mut self.plaza, &mut cx);
    }

    pub fn hear(&mut self, message: &Value) {
        let kind = message["type"].as_str().unwrap_or_default();
        self.with(|p, cx| p.heard(kind, message, cx));
    }

    /// What the last frame asked for, and the answers to it.
    pub fn answer(&mut self) {
        loop {
            for ask in std::mem::take(&mut self.asks) {
                match ask {
                    Ask::Say(m) => self.street.say(&m),
                    Ask::Sound(name, d) => self.sounds.push((self.now, name, d)),
                    Ask::Tell(words) => self.told.push(words),
                    Ask::Open(page) => self.opened.push(page),
                    _ => {}
                }
            }
            for message in self.street.heard() {
                self.hear(&message);
            }
            if self.asks.is_empty() {
                return;
            }
        }
    }

    pub fn step(&mut self, dt: f64) {
        self.now += dt;
        self.street.clock += dt * 1000.0;
        self.desk.step();
        self.with(|p, cx| p.step(dt as f32, cx));
        self.answer();
        self.draw();
        self.answer();
    }

    pub fn run(&mut self, seconds: f64) {
        (0..(seconds * 60.0).round() as u32).for_each(|_| self.step(1.0 / 60.0));
    }

    pub fn draw(&mut self) {
        loop {
            if let Some(pictures) = &mut self.pictures {
                pictures.deliver(&mut self.ui, true);
            }
            let (now, clock, ground, list) = (self.now, self.street.clock, self.ground, self.list);
            self.ui.invalidate();
            let Lab { plaza, ui, desk, asks, keep, lobby, calm, fine, dolls, .. } = self;
            ui.frame(now, |ui| {
                dolls.clear();
                if ground {
                    let w = ui.window();
                    ui.canvas(block().cover().inert(), |g, _| {
                        let id = g.res.images.get("ground");
                        g.image(id, w.to_rect(), Corners::default(), 1.0);
                    });
                }
                let mut cx = Cx {
                    desk,
                    asks,
                    dolls,
                    keep,
                    now,
                    clock,
                    calm: *calm,
                    fine: *fine,
                    online: true,
                    name: "biscuit",
                    lobby,
                };
                if list {
                    plaza.people(ui, &mut cx);
                } else {
                    plaza.view(Page::Plaza, ui, &mut cx);
                }
            });
            let Some(pictures) = &mut self.pictures else { return };
            pictures.collect(&mut self.ui);
            if !pictures.waiting() {
                return;
            }
        }
    }

    /// In the page's own pixels.
    pub fn hover(&mut self, x: f32, y: f32) {
        let at = vec2(x, y) * self.ui.scale();
        self.ui.event(Event::PointerMoved(at));
    }

    pub fn down(&mut self, x: f32, y: f32) {
        self.hover(x, y);
        self.draw();
        self.ui.event(Event::PointerDown(MouseButton::Left));
    }

    pub fn up(&mut self) {
        self.ui.event(Event::PointerUp(MouseButton::Left));
        self.draw();
        self.answer();
    }

    pub fn click(&mut self, x: f32, y: f32) {
        self.down(x, y);
        self.up();
    }

    /// Typed, as one letter or several.
    #[allow(dead_code)]
    pub fn write(&mut self, letters: &str) {
        self.ui.event(Event::Text(letters.into()));
        self.draw();
    }

    /// Where these words stand, the `n`th time.
    pub fn place(&mut self, words: &str, n: usize) -> Option<Vec2> {
        self.draw();
        let all = self.ui.written();
        let at = all.iter().filter(|(w, _)| w.eq_ignore_ascii_case(words)).nth(n).map(|(_, r)| r.center());
        at.map(|at| at * (1.0 / self.ui.scale()))
    }

    pub fn click_words(&mut self, words: &str) -> bool {
        self.place(words, 0).map(|at| self.click(at.x, at.y)).is_some()
    }

    /// Every word on the page.
    pub fn words(&mut self) -> Vec<String> {
        self.draw();
        self.ui.written().iter().map(|(w, _)| w.to_string()).collect()
    }

    pub fn press(name: &str) -> KeyPress {
        let character =
            |c: &str, code| KeyPress { key: Key::Character(c.into()), code, ..KeyPress::named(NamedKey::Enter) };
        match name {
            "Enter" => KeyPress::named(NamedKey::Enter),
            "Escape" => KeyPress::named(NamedKey::Escape),
            "Tab" => KeyPress::named(NamedKey::Tab),
            "ArrowLeft" => KeyPress::named(NamedKey::ArrowLeft),
            "ArrowRight" => KeyPress::named(NamedKey::ArrowRight),
            "ArrowUp" => KeyPress::named(NamedKey::ArrowUp),
            "ArrowDown" => KeyPress::named(NamedKey::ArrowDown),
            "Space" => character(" ", Code::Space),
            "1" => character("1", Code::Digit1),
            "2" => character("2", Code::Digit2),
            "e" => character("e", Code::KeyE),
            "b" => character("b", Code::KeyB),
            other => character(other, Code::Unidentified),
        }
    }

    /// As the game does it: the Drive-in hears it first, and the page when it points.
    pub fn key_down(&mut self, name: &str) {
        let key = Lab::press(name);
        let mut ours = false;
        self.with(|p, cx| ours = p.key(&key, cx));
        if !ours {
            self.ui.event(Event::Key(key));
        }
        self.draw();
        self.answer();
    }

    pub fn key_up(&mut self, name: &str) {
        let key = KeyPress { down: false, ..Lab::press(name) };
        self.with(|p, cx| _ = p.key(&key, cx));
        self.ui.event(Event::Key(key));
        self.draw();
        self.answer();
    }

    pub fn key(&mut self, name: &str) {
        self.key_down(name);
        self.key_up(name);
    }
}

/// More names than the other lab has people.
const MORE: [&str; 31] = [
    "mossy",
    "Ozzy B",
    "pancake",
    "Kettle",
    "sir_reginald",
    "dot",
    "plumtree",
    "Fennel",
    "half_past",
    "Orla",
    "tin can",
    "Wobbly Table",
    "nine",
    "Marigold",
    "soup",
    "Captain Lint",
    "velvet",
    "Birch",
    "OK then",
    "zigzag",
    "Pepperoni Pete",
    "quill",
    "Hazel",
    "lampshade",
    "Noodle",
    "the_real_ghost_9000",
    "Tully",
    "ivy",
    "Gus",
    "marble",
    "Sundial",
];

impl Lab {
    pub fn near(&mut self, on: bool) {
        self.plaza.inside().facing.at = on.then(|| ("them".into(), false));
    }

    /// Somebody's car with a few things on it, and its window.
    pub fn booth(&mut self, mine: bool) {
        use serde_json::json;
        let things: Vec<(Value, &str, i64)> = match mine {
            true => {
                [("kabuto", "epic", 2400), ("jetpack", "rare", 300)].map(|(n, t, p)| (self.street.mine(n), t, p)).into()
            }
            false => [
                ("wizard", "legendary", 2950),
                ("midas", "epic", 940),
                ("party", "common", 45),
                ("void", "epic", 1310),
                ("katana", "rare", 420),
            ]
            .map(|(n, t, p)| (self.street.theirs(n), t, p))
            .into(),
        };
        let sale = |(i, (item, tier, price)): (usize, &(Value, &str, i64))| json!({ "id": 40 + i, "item": item, "tier": tier, "price": price, "usual": price + 60 });
        let all: Vec<Value> = things.iter().enumerate().map(sale).collect();
        let who = if mine { "you" } else { "them" };
        let show: Vec<&Value> = all.iter().take(3).collect();
        let clock = self.street.clock;
        let car = json!({ "place": 2, "who": who, "car": "car.beetle", "show": show, "sale": all.len(), "at": clock });
        self.hear(&json!({ "type": "hub-cars", "cars": [car] }));
        self.with(|p, _| p.inside().cars.open(Some(2)));
        self.hear(&json!({ "type": "hub-car-list", "place": 2, "who": who, "things": all }));
        self.answer();
    }

    /// So many people, as the web's own lab has them.
    pub fn people(&mut self, n: usize) {
        use serde_json::json;
        const HATS: [&str; 9] = ["wizard", "cowboy", "chef", "viking", "pirate", "cone", "beanie", "samurai", "knight"];
        const CARDS: [&str; 5] = ["tide", "koi", "papercut", "visor", "slate"];
        let (mut all, mut friends) =
            (Vec::new(), json!({ "friends": [], "incoming": [], "outgoing": [], "blocked": [] }));
        for (i, name) in MORE.iter().take(n.saturating_sub(2)).enumerate() {
            let looks = json!({ "hat": { "d": format!("hat.{}", HATS[i % 9]) }, "card": { "d": format!("card.{}", CARDS[i % 5]) } });
            let (guest, busy) = (i % 9 == 5, i % 7 == 2 || i % 6 == 3);
            all.push(json!({ "id": name, "seat": i + 2, "name": name, "looks": looks, "guest": guest, "busy": busy, "trades": !guest && i % 10 != 7 }));
            let list = match i % 11 {
                0 | 3 => "friends",
                4 => "outgoing",
                6 => "incoming",
                8 => "blocked",
                _ => continue,
            };
            if !guest {
                friends[list].as_array_mut().unwrap().push(json!({ "name": name }));
            }
        }
        self.hear(&json!({ "type": "hub-meta", "players": all }));
        let mut api = self.street.api();
        api.insert("/friends?for=plaza".into(), friends);
        self.desk = Desk::pretend(api);
        self.list = true;
    }
}
