//! What lies over a match: its colours, with a window to see them in, and what stands there at all.
//! `settings-theme.tsx` of the web game.

use aim_ui::prelude::*;

use super::color::{color, paint_of};
use super::rows::{list, named, over_match, pick, slide, switch, way};
use super::{Book, Col, acts, chip, codes, percent, small};
use crate::kit::{self, Tone, big, slab, symbols, words};
use crate::settings::Settings;
use crate::settings::looks::Badge;
use crate::settings::theme::{self, Own, READY, Theme, Vars};

/// Where nobody says what our robot looks like.
const ROBOT: &str = "#99df2c";

pub fn view(ui: &mut Ui, b: &mut Book, s: &mut Settings) {
    let new = Settings::first();
    let robot = b.around.robot.unwrap_or(ROBOT).to_owned();
    b.group(ui, Col::Left, "Colors", |ui, b| {
        if b.here() {
            b.row(ui, "theme-window", "", |ui, _| window(ui, &theme::vars(&theme::chosen(s).theme, &robot)));
        }
        b.row(ui, "theme-pick", "theme hud colours black white plum clear skin", |ui, _| themes(ui, s, &robot));
        if s.hud.own.iter().any(|t| t.id == s.hud.theme) {
            b.row(ui, "theme-edit", "theme hud own background text mark opacity transparent name", |ui, _| {
                editor(ui, s, &robot);
            });
        }
        b.row(ui, "theme-code", "theme hud code share copy paste import export", |ui, _| {
            let now = theme::chosen(s);
            let code = theme::write_code(&now.name, &now.theme);
            codes::codes(
                ui,
                30.0,
                || code,
                |text| theme::read_code(text).is_some_and(|(name, t)| theme::add(s, &name, t)),
            );
        });
    });
    b.group(ui, Col::Right, "On screen", |ui, b| {
        b.row(ui, "hud-size", "size hud ui scale interface text too big small", |ui, _| {
            slide("Size", way(0.7, 1.5, 0.05), new.hud.size).show(percent).draw(ui, &mut s.hud.size);
        });
        b.row(ui, "names", "names over players nametags name tags plates enemy enemies", |ui, _| {
            // Kept as two switches: whether there are any, and whether only near.
            let of = |names: bool, near: bool| if !names { 2 } else { u8::from(near) };
            let mut now = of(s.names, s.hud.near);
            let all = [(0, "Always"), (1, "Near"), (2, "Off")];
            pick(ui, named("Names over players"), &mut now, of(new.names, new.hud.near), &all);
            (s.names, s.hud.near) = (now != 2, now == 1);
        });
        b.row(ui, "feed", "kill feed killfeed kills list who shot whom hud", |ui, _| {
            switch(ui, "Kill feed", "", &mut s.hud.feed, new.hud.feed, false);
        });
        b.row(ui, "badge", "kill badge medal double kill place position hud", |ui, _| {
            let all = [(Badge::Top, "Top"), (Badge::Low, "Low left"), (Badge::Off, "Off")];
            list(ui, named("Kill badge"), &mut s.hud.badge, new.hud.badge, &all);
        });
        b.row(ui, "chat", "hide chat messages mute turn off", |ui, _| {
            switch(ui, "Chat", "", &mut s.hud.chat, new.hud.chat, false);
        });
        b.row(ui, "speed", "show speed velocity hud speedometer", |ui, _| {
            switch(ui, "Speed", "", &mut s.speed, new.speed, false);
        });
        b.row(ui, "fps", "fps show frame rate counter", |ui, _| {
            switch(ui, "FPS", "", &mut s.numbers, new.numbers, false);
        });
        b.row(ui, "ping", "ping show scoreboard latency lag connection", |ui, _| {
            switch(ui, "Ping", "", &mut s.hud.ping, new.hud.ping, false);
        });
    });
}

// --- a piece of a match

/// The same as in the kill feed, which keeps its own to itself.
const GUN: Icon = Icon::new(
    "kill-gun",
    r##"<svg viewBox="0 -50 138 138" fill="currentColor"><path fill-rule="evenodd" d="M0 4h6v1h13V3.500h50V13h6.500v9.500H60V17H45.500L39.500 38H27l5.500-21H26L6 21.500V26H0zM6 10v6.500l15-3.300V10z"/><path d="M71 6h8.500V.5H86V6h3.500V.5H96V6h3.500V.5h6.500V6h3.500V.5h6.500V6h4V3h18v3.500h-6.500v6H138V16h-18v-3h-4v5.500h-6.500V13H106v5.500h-6.500V13H96v5.500h-6.500V13H86v5.500h-6.500V13H71z"/></svg>"##,
);

const PLACES: [(&str, &str); 2] = [("Bright", "lounge"), ("Dark", "causeway")];

#[derive(Default)]
struct Behind(usize);

fn edge(v: &Vars, size: f32) -> [Shadow; 2] {
    let ink = if v.edged { paint_of(&v.panel) } else { Color::TRANSPARENT };
    [Shadow::glow(size * 0.34, ink), Shadow { offset: vec2(0.0, size * 0.055), ..Shadow::glow(size * 0.13, ink) }]
}

/// Words on a panel, or on the game itself, whose edge is always dark.
fn word<'a>(v: &Vars, s: &'a str, style: TextStyle, color: &str) -> Text<'a> {
    let [soft, hard] = edge(v, style.size);
    line(s, style).color(paint_of(color)).shadow(soft).shadow(hard)
}

/// Where the window is, for the shade over a match.
pub fn window_id() -> Id {
    Id::global("theme window")
}

/// The parts of a match with the most to read, in a window of 500 by 283. Over a match they lie on the match
/// itself: the page's shade has a hole there.
fn window(ui: &mut Ui, v: &Vars) {
    let (id, over) = (window_id(), over_match());
    let at = ui.memory::<Behind>(id).0;
    let panel = paint_of(&v.panel).alpha(v.opacity as f32);
    block().id(id).height(283.0).round(if over { 0.0 } else { 5.0 }).clip().show(ui, |ui| {
        if !over {
            kit::image(ui, block().cover(), PLACES[at].1);
        }
        standing(ui, v);
        // The clock hangs from the top edge.
        let clock = row().inset(164.0, 0.0, Len::Auto, Len::Auto).size(132.0, 52.0).center().inert();
        clock.fill(panel).show(ui, |ui| _ = word(v, "4:12", big(37.0), &v.text).show(ui));
        kills(ui, v, panel);
        board(ui, v, panel);
        let chat = row().inset(18.0, Len::Auto, Len::Auto, 18.0).height(34.0).gap(9.0).pad_x(11.0);
        chat.align(Align::Center).round(4.0).fill(panel).inert().show(ui, |ui| {
            word(v, "Mossy", words(18.0), &v.dim).show(ui);
            word(v, "Nice shot", words(18.0), &v.text).show(ui);
        });
        if over {
            return;
        }
        let foot = row().inset(Len::Auto, Len::Auto, 12.0, 14.0);
        foot.show(ui, |ui| {
            if chip(ui, symbols::NEXT, PLACES[at].0) {
                ui.memory::<Behind>(id).0 = (at + 1) % PLACES.len();
            }
        });
    });
}

fn standing(ui: &mut Ui, v: &Vars) {
    row().at(18.0, 7.0).height(74.0).gap(5.0).align(Align::End).inert().show(ui, |ui| {
        kit::on_match("14", big(69.0), paint_of(&v.on_mark)).show(ui);
        kit::on_match("/25", big(31.0), kit::BRIGHT).margin_bottom(5.0).show(ui);
    });
    let mark = paint_of(&v.on_mark);
    ui.canvas(block().at(16.0, 83.0).size(174.0, 17.0).inert(), |p, size| {
        p.shape(size.to_rect(), Corners::round(3.0), kit::NIGHT, None);
        let r = size.to_rect().inset(2.0);
        p.fill(r, Color::hex(0x4B4A4B));
        p.fill(rect(r.x, r.y, r.w * 0.56, r.h), mark);
    });
}

fn kills(ui: &mut Ui, v: &Vars, panel: Color) {
    let lines = [("You", "Juniper", true), ("Mossy", "Kettle", false)];
    col().inset(Len::Auto, 16.0, 16.0, Len::Auto).gap(6.0).align(Align::End).inert().show(ui, |ui| {
        for (by, to, ours) in lines {
            let ink = if ours { &v.text } else { &v.dim };
            let mut el = row().key(by).height(31.0).gap(9.0).pads(if ours { 11.0 } else { 10.0 }, 0.0, 11.0, 0.0);
            el = el.align(Align::Center).fill(panel);
            if ours {
                el = el.bar_left(5.0, paint_of(&v.mark)).pads(16.0, 0.0, 11.0, 0.0);
            }
            el.show(ui, |ui| {
                word(v, by, words(18.0), ink).show(ui);
                let gun = block().size(66.0, 18.0).rigid();
                ui.canvas(gun, |p, _| p.icon(GUN, rect(0.0, -24.0, 66.0, 66.0), paint_of(ink)));
                if ours {
                    kit::image(ui, block().size(20.0, 20.0).rigid(), "headshot");
                }
                word(v, to, words(18.0), ink).show(ui);
            });
        }
    });
}

fn board(ui: &mut Ui, v: &Vars, panel: Color) {
    let under = if over_match() { 16.0 } else { 58.0 };
    let el = col().inset(Len::Auto, Len::Auto, 16.0, under).width(320.0).pad(8.0).gap(6.0).inert();
    el.fill(panel).show(ui, |ui| {
        for (i, (name, kills, me)) in [("You", "14", true), ("Mossy", "12", false)].into_iter().enumerate() {
            let light = paint_of(&v.text).alpha(if me { 0.16 } else { 0.1 });
            let mut el = row()
                .key(i)
                .height(50.0)
                .align(Align::Center)
                .fill(panel.mix(light.alpha(1.0), light.a).alpha(panel.a));
            if me {
                el = el.bar_left(5.0, paint_of(&v.mark));
            }
            el.show(ui, |ui| {
                row().width(40.0).center().show(ui, |ui| {
                    _ = word(v, ["1", "2"][i], big(32.0), &v.text).show(ui);
                });
                word(v, name, words(20.0), &v.text).expand(1.0).show(ui);
                row().width(82.0).center().show(ui, |ui| _ = word(v, kills, big(32.0), &v.text).show(ui));
            });
        }
    });
}

// --- the themes

/// Each in its own colours, over a piece of a map.
fn themes(ui: &mut Ui, s: &mut Settings, robot: &str) {
    let now = theme::chosen(s).id.clone();
    let mut take = None;
    let mut plus = false;
    grid(&[Track::Fr(1.0); 4]).gaps(12.0, 18.0).pads(0.0, 24.0, 0.0, 8.0).show(ui, |ui| {
        for t in READY.sets.iter().chain(&s.hud.own) {
            let on = t.id == now;
            let tone = if on { Tone::Paper } else { Tone::Plum };
            let one = slab("").key(&t.id).tone(tone).pad(5.0).height(62.0);
            if one.holding(ui, |ui, _| swatch(ui, t, robot)).clicked && !on {
                take = Some(t.id.clone());
            }
        }
        let full = s.hud.own.len() >= READY.own;
        let more = slab("").key("plus").height(62.0).pad(0.0).center().off(full);
        plus = more.holding(ui, |ui, cloth| kit::sym(ui, symbols::PLUS, 27.0, cloth)).clicked;
    });
    if let Some(id) = take {
        s.hud.theme = id;
    }
    if plus {
        let like = theme::chosen(s).theme.clone();
        theme::add(s, "", like);
    }
}

fn swatch(ui: &mut Ui, t: &Own, robot: &str) {
    let v = theme::vars(&t.theme, robot);
    let el = row().expand(1.0).min_width(0.0).height(52.0).round(3.0).clip().gap(9.0).pad_x(10.0);
    el.align(Align::Center).inert().show(ui, |ui| {
        block().at(-60.0, -40.0).size(276.0, 155.0).show(ui, |ui| {
            kit::image(ui, block().cover(), "lounge.card");
        });
        block().cover().fill(paint_of(&v.panel).alpha(v.opacity as f32)).leaf(ui);
        let mut bar = block().size(10.0, 24.0).round(2.0).rigid().fill(paint_of(&v.mark));
        if v.edged {
            bar = bar.shadow(Shadow::glow(5.0, paint_of(&v.panel)));
        }
        bar.leaf(ui);
        word(&v, &t.name, kit::LABEL, &v.text).min_width(0.0).show(ui);
    });
}

/// "Delete" was pressed once, on this one, and asks whether we are sure.
#[derive(Default)]
struct Sure(Option<String>);

/// Our own one, while it is chosen. Colours that would not read are shown as they will be drawn.
fn editor(ui: &mut Ui, s: &mut Settings, robot: &str) {
    let Some(i) = s.hud.own.iter().position(|t| t.id == s.hud.theme) else { return };
    let mut t = s.hud.own[i].clone();
    let vars = theme::vars(&t.theme, robot);
    let id = ui.id("editor");
    named("Name").show(ui, |ui| name(ui, id, &mut t));
    named("Panel").show(ui, |ui| _ = color(ui, id.child("bg"), 210.0, &mut t.theme.bg, None));
    // The colour it is drawn with, where that is another one.
    let moved = |ui: &mut Ui, chosen: &str, drawn: &str| {
        if !chosen.eq_ignore_ascii_case(drawn) {
            block().size(27.0, 27.0).round(3.0).fill(paint_of(drawn)).leaf(ui);
        }
    };
    named("Text").show(ui, |ui| {
        moved(ui, &t.theme.text, &vars.text);
        color(ui, id.child("text"), 210.0, &mut t.theme.text, None);
    });
    named("You").show(ui, |ui| {
        let own = t.theme.mark.clone().unwrap_or_else(|| robot.to_owned());
        moved(ui, &own, &vars.mark);
        let tone = if t.theme.mark.is_none() { Tone::Paper } else { Tone::Plum };
        if small("").key("robot").sym(symbols::ROBOT).tone(tone).show(ui).clicked {
            t.theme.mark = if t.theme.mark.is_none() { Some(t.theme.text.clone()) } else { None };
        }
        let mut mark = own.clone();
        if color(ui, id.child("mark"), 210.0, &mut mark, None) {
            t.theme.mark = Some(mark);
        }
    });
    let mut opacity = f64::from(t.theme.opacity);
    let show = |v: f64| format!("{v:.0}%");
    if slide("Opacity", way(0.0, 100.0, 1.0), opacity).show(show).draw(ui, &mut opacity) {
        t.theme.opacity = opacity as u8;
    }
    let (mut copy, mut gone) = (false, false);
    let sure = ui.memory::<Sure>(id).0.as_deref() == Some(t.id.as_str());
    acts(ui, 18.0, |ui| {
        copy = small("Duplicate").sym(symbols::PLUS).off(s.hud.own.len() >= READY.own).show(ui).clicked;
        let tone = if sure { Tone::Red } else { Tone::Plum };
        let r = small(if sure { "Sure?" } else { "Delete" }).key("delete").sym(symbols::CLOSE).tone(tone).show(ui);
        gone = r.clicked && sure;
        if r.clicked {
            ui.memory::<Sure>(id).0 = (!sure).then(|| t.id.clone());
        } else if sure && !r.focused {
            ui.memory::<Sure>(id).0 = None;
        }
    });
    if gone {
        s.hud.own.remove(i);
        s.hud.theme = String::new();
        return;
    }
    let like: Theme = t.theme.clone();
    s.hud.own[i] = t;
    if copy {
        theme::add(s, "", like);
    }
}

/// The name as it is typed, blanks and all.
#[derive(Default)]
struct Typing(Option<String>);

fn name(ui: &mut Ui, id: Id, t: &mut Own) {
    let id = id.child("name");
    let focused = ui.focused() == Some(id);
    let kept = ui.memory::<Typing>(id).0.take().filter(|_| focused);
    let mut typed = kept.unwrap_or_else(|| t.name.clone());
    row().size(210.0, 46.0).round(5.0).fill(kit::palette().slot).rigid().show(ui, |ui| {
        kit::place::field(ui, id, "Name", Default::default());
        let f = field(&mut typed).id(id).style(kit::LABEL).max_chars(READY.name).plain();
        let f = f.with(|e| e.expand(1.0).height(46.0).pad_x(14.0)).show(ui);
        let clean = theme::clean_name(&typed);
        if f.changed && !clean.is_empty() {
            t.name = clean;
        }
        if f.submitted {
            ui.blur();
        }
    });
    ui.memory::<Typing>(id).0 = Some(typed);
}
