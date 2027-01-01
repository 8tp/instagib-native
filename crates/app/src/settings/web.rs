//! Our settings as the web game keeps them, and back: `src/settings/codec.ts` and `stored.ts`. That is what
//! `IGS-` codes carry. What only the web game knows is kept and given back as it came.

use std::sync::LazyLock;

use ig_pads::code;
use ig_pads::stick::plain;
use serde_json::{Map, Value, json};

use super::binds::{bind_named, name_of};
use super::looks::{Badge, HitMark, Side};
use super::theme::{Own, clean_own, is_hex};
use super::{Action, Crosshair, Keys, Settings, Shape, flat::FLAT, theme};
use crate::ears::HitSound;

/// Each of our actions under its name there, and under that of its second key where it has one.
const ACTIONS: [(&str, Option<&str>, Action); 16] = [
    ("fire", Some("fireAlt"), Action::Fire),
    ("boost", Some("boostAlt"), Action::Boost),
    ("forward", None, Action::Forward),
    ("back", None, Action::Back),
    ("left", None, Action::Left),
    ("right", None, Action::Right),
    ("jump", None, Action::Jump),
    ("dash", None, Action::Dash),
    ("zoom", None, Action::Zoom),
    ("scoreboard", None, Action::Scores),
    ("chat", None, Action::Chat),
    ("taunt", None, Action::Taunt),
    ("inspect", None, Action::Inspect),
    ("view", None, Action::View),
    ("nextSong", None, Action::NextSong),
    ("restart", None, Action::Restart),
];

/// Takes what it knows out of what came, one name after the other. What is left is the web game's own.
struct Bag(Map<String, Value>);

impl Bag {
    fn number(&mut self, name: &str, to: &mut f64) {
        if let Some(v) = self.0.remove(name).as_ref().and_then(Value::as_f64) {
            *to = v;
        }
    }

    fn flag(&mut self, name: &str, to: &mut bool) {
        if let Some(v) = self.0.remove(name).as_ref().and_then(Value::as_bool) {
            *to = v;
        }
    }

    /// The other way round.
    fn not(&mut self, name: &str, to: &mut bool) {
        let mut v = !*to;
        self.flag(name, &mut v);
        *to = !v;
    }

    fn color(&mut self, name: &str, to: &mut String) {
        if let Some(Value::String(v)) = self.0.remove(name).filter(|v| v.as_str().is_some_and(is_hex)) {
            *to = v;
        }
    }

    /// One of a few words. Unset is as the game comes.
    fn word<T>(&mut self, name: &str, to: &mut T, of: impl Fn(&str) -> Option<T>, new: T) {
        let word = self.0.remove(name);
        *to = word.as_ref().and_then(Value::as_str).and_then(of).unwrap_or(new);
    }

    /// True when the word is this one.
    fn is(&mut self, name: &str, word: &str) -> bool {
        self.0.remove(name).is_some_and(|v| v == word)
    }
}

fn keys(had: Option<Value>, rest: &mut Map<String, Value>) -> Keys {
    let mut keys = Keys::default();
    let Some(Value::Object(mut had)) = had else { return keys };
    let mut used = Vec::new();
    let mut read = |name: &str| {
        let word = had.remove(name)?;
        let bind = word.as_str().and_then(bind_named);
        used.extend(bind);
        Some(bind)
    };
    let found = ACTIONS.map(|(name, alt, action)| (action, [read(name), alt.and_then(&mut read)]));
    for (action, two) in found {
        for (nth, one) in two.into_iter().enumerate() {
            let own = &mut keys.0[action as usize][nth];
            *own = match one {
                Some(bind) => bind,
                // New since then: its key, unless somebody has given that one to something else.
                None => own.filter(|b| !used.contains(b)),
            };
        }
    }
    if !had.is_empty() {
        rest.insert("keybinds".into(), had.into());
    }
    keys
}

fn crosshair(had: Option<Value>) -> Crosshair {
    let mut c = Crosshair::default();
    let Some(Value::Object(had)) = had else { return c };
    let mut had = Bag(had);
    had.word("style", &mut c.style, Shape::of, Shape::Cross);
    for (name, to) in [
        ("size", &mut c.size),
        ("thickness", &mut c.thickness),
        ("gap", &mut c.gap),
        ("dotSize", &mut c.dot),
        ("outlineThickness", &mut c.outline_width),
    ] {
        had.number(name, to);
    }
    had.color("color", &mut c.color);
    had.color("outlineColor", &mut c.outline_color);
    had.flag("outline", &mut c.outline);
    c
}

/// What the web game wrote, over `s`. What is not there stays as it is.
pub(super) fn take(s: &mut Settings, web: Map<String, Value>) {
    let mut w = Bag(web);
    // Automatic graphics belong to the machine the code came from.
    let auto = w.0.remove("gfxAuto").and_then(|v| v.as_bool());
    s.picture.auto = auto.filter(|auto| !auto);
    if auto == Some(true) {
        for name in ["resolutionScale", "lowSpec", "plainWater", "bloom", "shadows", "antialias", "vignette"] {
            w.0.remove(name);
        }
    }
    for (name, to) in [
        ("sensitivity", &mut s.sensitivity),
        ("dpi", &mut s.dpi),
        ("vertScale", &mut s.vertical),
        ("zoomSens", &mut s.zoom_sensitivity),
        ("fov", &mut s.fov),
        ("zoomFov", &mut s.zoom_fov),
        ("volume", &mut s.volume),
        ("sfxVolume", &mut s.effects),
        ("announcerVolume", &mut s.announcer),
        ("musicVolume", &mut s.sound.music_volume),
        ("killVolume", &mut s.sound.kill),
        ("viewmodelMotion", &mut s.gun.motion),
        ("gunSize", &mut s.gun.size),
        ("beamWidth", &mut s.beam.width),
        ("beamGlow", &mut s.beam.glow),
        ("beamTime", &mut s.beam.time),
        ("uiScale", &mut s.hud.size),
        ("worldBrightness", &mut s.walls.bright),
        ("mapLight", &mut s.walls.light),
        ("resolutionScale", &mut s.picture.scale),
        ("bloomIntensity", &mut s.picture.bloom_strength),
        ("enemyOutlineWidth", &mut s.others.outline_width),
    ] {
        w.number(name, to);
    }
    for (name, to) in [
        ("holdToHop", &mut s.hop),
        ("reducedEffects", &mut s.calm),
        ("showSpeed", &mut s.speed),
        ("showFps", &mut s.numbers),
        ("showPing", &mut s.hud.ping),
        ("captions", &mut s.captions),
        ("announcerEnabled", &mut s.speaks),
        ("uiSounds", &mut s.sound.pages),
        ("musicShuffle", &mut s.sound.shuffle),
        ("matchTunes", &mut s.sound.tunes),
        ("hideViewmodel", &mut s.gun.hidden),
        ("showHands", &mut s.gun.hands),
        ("plainWater", &mut s.picture.plain_water),
        ("shadows", &mut s.picture.shadows),
        ("antialias", &mut s.picture.smooth),
        ("vignette", &mut s.picture.corners),
        ("bloom", &mut s.picture.bloom),
        ("enemyBright", &mut s.others.bright),
        ("enemyOutline", &mut s.others.outline),
        ("partingShots", &mut s.others.parting),
        ("gamesCorner", &mut s.hall),
    ] {
        w.flag(name, to);
    }
    w.not("lowSpec", &mut s.fine);
    w.not("hideChat", &mut s.hud.chat);
    w.color("worldColor", &mut s.walls.tint);
    w.color("enemyColor", &mut s.others.color);
    w.color("enemyOutlineColor", &mut s.others.outline_color);
    s.hit.color = "#ff4d2e".into();
    w.color("hitColor", &mut s.hit.color);
    w.word("gunSide", &mut s.gun.side, Side::of, Side::Right);
    w.word("hitMark", &mut s.hit.mark, HitMark::of, HitMark::Cross);
    w.word("killBadge", &mut s.hud.badge, Badge::of, Badge::Top);
    w.word("hitSound", &mut s.sound.hit, ring, HitSound::Tick);
    (s.names, s.hud.near) = match w.0.remove("names").as_ref().and_then(Value::as_str) {
        Some("near") => (true, true),
        Some("off") => (false, false),
        _ => (true, false),
    };
    s.flip = w.is("lookUp", "down");
    s.hud.feed = !w.is("killFeed", "off");
    s.beam.push = !w.is("push", "off");
    s.picture.less_shots = w.is("otherShots", "less");
    s.picture.less_kills = w.is("killFx", "less");
    s.walls.flat = w.is("mapStyle", "flat");
    let sets = |id: &str| (id == "own" || FLAT.sets.iter().any(|f| f.id == id)).then(|| id.to_owned());
    w.word("mapColors", &mut s.walls.colors, sets, FLAT.sets[0].id.clone());
    s.walls.own = w.0.remove("mapOwn").and_then(|v| serde_json::from_value(v).ok());
    let own = w.0.remove("hudThemes").and_then(|v| match v {
        Value::Array(all) => Some(all.into_iter().filter_map(|t| serde_json::from_value::<Own>(t).ok()).collect()),
        _ => None,
    });
    s.hud.own = clean_own(own.unwrap_or_default());
    let theme = w.0.remove("hudTheme").and_then(|v| v.as_str().map(Into::into));
    s.hud.theme = theme.unwrap_or_default();
    if let Some(Value::Object(at)) = w.0.remove("viewmodelOffset") {
        for (to, axis) in s.gun.offset.iter_mut().zip(["x", "y", "z"]) {
            *to = at.get(axis).and_then(Value::as_f64).unwrap_or(0.0);
        }
    }
    if let Some(Value::String(voice)) = w.0.remove("announcerPack") {
        s.sound.voice = voice;
    }
    if let Some(mode) = w.0.remove("music").and_then(|v| serde_json::from_value(v).ok()) {
        s.sound.music = mode;
    }
    s.pad = w.0.remove("pad").unwrap_or_default();
    s.crosshair = crosshair(w.0.remove("crosshair"));
    let had = w.0.remove("keybinds");
    s.keys = keys(had, &mut w.0);
    s.web = w.0;
}

fn ring(word: &str) -> Option<HitSound> {
    serde_json::from_value(word.into()).ok()
}

/// All of it as the web game writes it.
fn give(s: &Settings) -> Map<String, Value> {
    let n = plain;
    let c = &s.crosshair;
    let mut all = Map::new();
    let mut put = |more: Value| all.extend(more.as_object().cloned().unwrap_or_default());
    put(json!({
        "sensitivity": n(s.sensitivity), "dpi": n(s.dpi), "vertScale": n(s.vertical), "zoomSens": n(s.zoom_sensitivity),
        "fov": n(s.fov), "zoomFov": n(s.zoom_fov), "volume": n(s.volume), "sfxVolume": n(s.effects),
        "announcerVolume": n(s.announcer), "announcerEnabled": s.speaks, "announcerPack": s.sound.voice,
        "music": s.sound.music, "musicVolume": n(s.sound.music_volume), "musicShuffle": s.sound.shuffle,
        "matchTunes": s.sound.tunes, "uiSounds": s.sound.pages, "captions": s.captions,
        "hideViewmodel": s.gun.hidden, "showHands": s.gun.hands, "viewmodelMotion": n(s.gun.motion),
        "viewmodelOffset": { "x": n(s.gun.offset[0]), "y": n(s.gun.offset[1]), "z": n(s.gun.offset[2]) },
    }));
    put(json!({
        "showFps": s.numbers, "showPing": s.hud.ping, "uiScale": n(s.hud.size),
        "hideChat": !s.hud.chat, "holdToHop": s.hop, "reducedEffects": s.calm,
        "resolutionScale": n(s.picture.scale), "lowSpec": !s.fine, "plainWater": s.picture.plain_water,
        "bloom": s.picture.bloom, "bloomIntensity": n(s.picture.bloom_strength), "shadows": s.picture.shadows,
        "antialias": s.picture.smooth, "vignette": s.picture.corners,
        "worldColor": s.walls.tint, "worldBrightness": n(s.walls.bright),
        "enemyColor": s.others.color, "enemyBright": s.others.bright, "enemyOutline": s.others.outline,
        "enemyOutlineColor": s.others.outline_color, "enemyOutlineWidth": n(s.others.outline_width),
        "outlineOffered": true, "partingShots": s.others.parting, "gamesCorner": s.hall,
    }));
    put(json!({
        "crosshair": {
            "style": c.style, "color": c.color, "size": n(c.size), "thickness": n(c.thickness), "gap": n(c.gap),
            "dotSize": n(c.dot), "outline": c.outline, "outlineThickness": n(c.outline_width),
            "outlineColor": c.outline_color,
        },
    }));
    if let Some(auto) = s.picture.auto {
        put(json!({ "gfxAuto": auto }));
    }
    // Unset is how the game comes, and the web game keeps it that way.
    let new = Settings::first();
    let mut odd = |name: &str, differs: bool, v: Value| {
        if differs {
            all.insert(name.into(), v);
        }
    };
    odd("gunSize", s.gun.size != new.gun.size, n(s.gun.size));
    odd("gunSide", s.gun.side != new.gun.side, s.gun.side.word().into());
    odd("killVolume", s.sound.kill != new.sound.kill, n(s.sound.kill));
    odd("beamWidth", s.beam.width != new.beam.width, n(s.beam.width));
    odd("beamGlow", s.beam.glow != new.beam.glow, n(s.beam.glow));
    odd("beamTime", s.beam.time != new.beam.time, n(s.beam.time));
    odd("push", !s.beam.push, "off".into());
    odd("hitMark", s.hit.mark != new.hit.mark, s.hit.mark.word().into());
    odd("hitColor", s.hit.color != new.hit.color, s.hit.color.clone().into());
    odd("hitSound", s.sound.hit != new.sound.hit, json!(s.sound.hit));
    odd("showSpeed", s.speed, true.into());
    odd("killBadge", s.hud.badge != new.hud.badge, s.hud.badge.word().into());
    odd("names", !s.names || s.hud.near, if s.names { "near" } else { "off" }.into());
    odd("killFeed", !s.hud.feed, "off".into());
    odd("lookUp", s.flip, "down".into());
    odd("otherShots", s.picture.less_shots, "less".into());
    odd("killFx", s.picture.less_kills, "less".into());
    odd("mapStyle", s.walls.flat, "flat".into());
    odd("mapColors", s.walls.colors != new.walls.colors, s.walls.colors.clone().into());
    odd("mapOwn", s.walls.own.is_some(), json!(s.walls.own));
    odd("mapLight", s.walls.light != new.walls.light, n(s.walls.light));
    odd("hudTheme", theme::chosen(s).id != theme::READY.sets[0].id, s.hud.theme.clone().into());
    odd("hudThemes", !s.hud.own.is_empty(), json!(s.hud.own));
    odd("pad", !s.pad.is_null(), s.pad.clone());
    let mut keys = Map::new();
    for (name, alt, action) in ACTIONS {
        let two = s.keys.0[action as usize];
        // There is one key for most actions over there: the first that is set.
        let first = if alt.is_some() { two[0] } else { two[0].or(two[1]) };
        keys.insert(name.into(), first.map_or(String::new(), |b| name_of(&b)).into());
        if let Some(alt) = alt {
            keys.insert(alt.into(), two[1].map_or(String::new(), |b| name_of(&b)).into());
        }
    }
    for (name, v) in &s.web {
        match v {
            Value::Object(theirs) if name == "keybinds" => keys.extend(theirs.clone()),
            _ => _ = all.insert(name.clone(), v.clone()),
        }
    }
    all.insert("keybinds".into(), keys.into());
    all
}

/// For browsers, whose `atob` knows no letters beyond Latin: those are written as JSON may write them.
fn ascii(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if c.is_ascii() {
            out.push(c);
        } else {
            let mut two = [0; 2];
            c.encode_utf16(&mut two).iter().for_each(|unit| out.push_str(&format!("\\u{unit:04x}")));
        }
    }
    out
}

/// How the web game comes.
static FIRST: LazyLock<Map<String, Value>> = LazyLock::new(|| {
    let mut all: Map<String, Value> = super::content("first");
    all.extend(super::content::<Map<String, Value>>("play"));
    all
});

pub(super) fn first() -> Map<String, Value> {
    FIRST.clone()
}

impl Settings {
    /// Everything that means something on another computer, for a browser too: `encodeSettings`.
    pub fn code(&self) -> String {
        format!("IGS-{}", code::write(ascii(&Value::Object(give(self)).to_string()).as_bytes()))
    }

    /// Somebody's whole settings over how the game comes. What belongs to this computer, its screen and its
    /// mouse, stays ours. None: it is no such code.
    pub fn with_code(&self, text: &str) -> Option<Settings> {
        let text = text.trim();
        let body = text.get(..4).filter(|c| c.eq_ignore_ascii_case("IGS-")).map_or(text, |_| &text[4..]);
        // What a browser writes is Latin letters, one byte each.
        let bytes = code::read(body)?;
        let json = String::from_utf8(bytes).unwrap_or_else(|e| e.into_bytes().iter().map(|b| *b as char).collect());
        let Value::Object(mut theirs) = serde_json::from_str(&json).ok()? else { return None };
        offer_outline(&mut theirs);
        let mut all = first();
        all.extend(theirs);
        // What a code does not say is as the game comes, and not as we had it.
        let mut s = Settings {
            server: self.server.clone(),
            fullscreen: self.fullscreen,
            frames: self.frames,
            limit: self.limit,
            begun: self.begun,
            stood: self.stood,
            discord: self.discord,
            bots: self.bots,
            skill: self.skill,
            map: self.map.clone(),
            updates: self.updates,
            sharp: self.sharp,
            newer: self.newer.clone(),
            ..Settings::first().clone()
        };
        s.sound.heard.clone_from(&self.sound.heard);
        take(&mut s, all);
        Some(s.checked())
    }
}

/// Enemies are outlined since a while. Settings from before get it switched on once: `offerOutline`.
fn offer_outline(s: &mut Map<String, Value>) {
    let is = |name: &str| s.get(name).is_some_and(|v| *v == true);
    if is("outlineOffered") || is("enemyOutline") {
        return;
    }
    let color = s.get("enemyOutlineColor").is_none_or(|v| v == "#ffffff");
    let width = s.get("enemyOutlineWidth").is_none_or(|v| v.as_f64() == Some(2.0));
    s.remove("enemyOutline");
    if color && width {
        s.remove("enemyOutlineColor");
        s.remove("enemyOutlineWidth");
    }
}
