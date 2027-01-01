//! The page that leads into the range, under a mouse and a keyboard.

mod app;

use std::collections::HashMap;

use aim_ui::geom::vec2;
use aim_ui::input::{Code, Event, Key, KeyPress, Modifiers, MouseButton, NamedKey};
use aim_ui::{Options, Ui};
use app::{App, folder};
use ig_desk::Desk;
use ig_shell::{Ask, Page, kit};
use ig_training::range::Way;
use ig_training::tables::Drill;

struct Window {
    app: App,
    ui: Ui,
}

fn window(name: &str) -> Window {
    let mut ui = Ui::new(Options { system_fonts: false });
    ui.set_theme(kit::theme());
    ui.set_window(1440, 810, kit::scale(1440, 810));
    ui.written();
    let app = App::new(Desk::pretend(HashMap::new()), folder(name), 1_798_761_600_000.0);
    let mut window = Window { app, ui };
    window.app.open(Page::Training);
    window.draw();
    window
}

impl Window {
    /// Until everything has come in.
    fn draw(&mut self) {
        let Window { app, ui } = self;
        for _ in 0..60 {
            app.frame();
            app.now += 1.0 / 60.0;
            let now = app.now;
            ui.invalidate();
            ui.frame(now, |ui| app.draw(Page::Training, ui));
        }
    }

    fn click(&mut self, words: &str) {
        let found = self.ui.written().iter().find(|(w, _)| w == words);
        let at = found.unwrap_or_else(|| panic!("{words} is not there")).1.center();
        for event in [
            Event::PointerMoved(vec2(at.x, at.y)),
            Event::PointerDown(MouseButton::Left),
            Event::PointerUp(MouseButton::Left),
        ] {
            self.ui.event(event);
            self.draw();
        }
    }

    fn key(&mut self, code: Code, key: Key) {
        for down in [true, false] {
            let press = KeyPress { code, key: key.clone(), mods: Modifiers::empty(), down, repeat: false };
            self.ui.event(Event::Key(press));
            self.draw();
        }
    }

    /// What the page asked for, and what the range is to begin with.
    fn asked(&mut self) -> (Vec<Ask>, Option<Way>) {
        (std::mem::take(&mut self.app.asks), self.app.link.wanted())
    }
}

#[test]
fn a_line_a_digit_and_the_slab_lead_into_the_range() {
    let mut w = window("page-lead");
    assert_eq!(w.asked(), (vec![], None), "nothing by itself");
    w.click("Flick");
    assert_eq!(w.asked(), (vec![Ask::Resume], Some(Way::Drill(Drill::Flick))));
    w.key(Code::Digit9, Key::Character("9".into()));
    assert_eq!(w.asked(), (vec![Ask::Resume], Some(Way::Drill(Drill::Course))));
    w.click("Play");
    assert_eq!(w.asked(), (vec![Ask::Resume], Some(Way::Hub)));
    w.key(Code::Digit1, Key::Character("1".into()));
    assert_eq!(w.asked(), (vec![Ask::Resume], Some(Way::Drill(Drill::Warmup))));
}

#[test]
fn the_keyboard_alone_is_enough() {
    let mut w = window("page-keys");
    // Back, then the lines from the top.
    let mut ways = Vec::new();
    for _ in 0..11 {
        w.key(Code::Tab, Key::Named(NamedKey::Tab));
        w.key(Code::Enter, Key::Named(NamedKey::Enter));
        ways.push(w.asked());
    }
    assert_eq!(ways[0].0, [Ask::Back]);
    let drills: Vec<_> = ways[1..10].iter().map(|(_, way)| way.unwrap()).collect();
    assert_eq!(drills, Drill::ALL.map(Way::Drill));
    assert_eq!(ways[10], (vec![Ask::Resume], Some(Way::Hub)));
}

#[test]
fn back_and_escape_go_back() {
    let mut w = window("page-back");
    w.click("Back");
    assert_eq!(w.asked(), (vec![Ask::Back], None));
    w.key(Code::Escape, Key::Named(NamedKey::Escape));
    assert_eq!(w.asked(), (vec![Ask::Back], None));
}
