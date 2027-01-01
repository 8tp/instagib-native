//! What a press reaches when something lies over a button.

use aim_ui::input::{Event, KeyPress, MouseButton, NamedKey};
use aim_ui::prelude::*;
use aim_ui::{Options, Ui};
use ig_shell::kit;

/// How often the button was pressed by one click at its middle, with `over` lying on it.
fn pressed(over: impl Fn(&mut Ui)) -> u32 {
    let mut ui = Ui::new(Options { system_fonts: false });
    ui.set_theme(kit::theme());
    ui.set_window(800, 600, 1.0);
    let mut times = 0;
    let mut now = 0.0;
    let mut frame = |ui: &mut Ui, happens: Option<Event>| {
        if let Some(event) = happens {
            ui.event(event);
        }
        now += 0.016;
        ui.invalidate();
        ui.frame(now, |ui| {
            let button = block().at(300.0, 200.0).size(200.0, 60.0).id(Id::global("button")).clickable();
            times += u32::from(button.leaf(ui).clicked);
            over(ui);
        });
    };
    frame(&mut ui, None);
    frame(&mut ui, Some(Event::PointerMoved(vec2(400.0, 230.0))));
    frame(&mut ui, Some(Event::PointerDown(MouseButton::Left)));
    frame(&mut ui, Some(Event::PointerUp(MouseButton::Left)));
    frame(&mut ui, None);
    times
}

#[test]
fn a_message_over_a_button_takes_no_press() {
    assert_eq!(pressed(|_| {}), 1);
    let note = || col().inset(0.0, 190.0, 0.0, Len::Auto).align(Align::Center);
    let words = |ui: &mut Ui| _ = line("You got 50", kit::LABEL).show(ui);
    assert_eq!(pressed(|ui| _ = note().inert().show(ui, words)), 1);
    // In a layer of its own, as the messages of the program are.
    assert_eq!(
        pressed(|ui| ui.float("told", Level::Toast, Place::Window, false, |ui| _ = note().inert().show(ui, words))),
        1
    );
    // Something disabled in it is no obstacle either.
    let off = |ui: &mut Ui| _ = block().size(300.0, 80.0).clickable().leaf(ui);
    assert_eq!(pressed(|ui| _ = note().inert().show(ui, off)), 1);
}

#[test]
fn a_panel_over_a_button_keeps_it_from_every_press() {
    let panel = || col().at(250.0, 150.0).size(300.0, 200.0).block_pointer();
    assert_eq!(pressed(|ui| _ = panel().leaf(ui)), 0);
    // With something disabled right there.
    let off = |ui: &mut Ui| _ = block().size(300.0, 200.0).clickable().inert().leaf(ui);
    assert_eq!(pressed(|ui| _ = panel().show(ui, off)), 0);
}

#[test]
fn a_key_is_down_until_it_comes_up_or_the_window_is_left() {
    let mut ui = Ui::new(Options { system_fonts: false });
    ui.set_theme(kit::theme());
    ui.set_window(800, 600, 1.0);
    let press = |down| Event::Key(KeyPress { down, ..KeyPress::named(NamedKey::Enter) });
    let mut now = 0.0;
    let mut down = |event: Event| {
        ui.event(event);
        now += 0.016;
        ui.invalidate();
        ui.frame(now, |_| {});
        ui.key_is_down()
    };
    assert!(down(press(true)) && !down(press(false)) && down(press(true)));
    assert!(!down(Event::WindowFocus(false)), "nobody says so when it comes up elsewhere");
}

#[test]
fn a_pointer_is_somebody_only_when_it_moves() {
    let mut ui = Ui::new(Options { system_fonts: false });
    ui.set_theme(kit::theme());
    ui.set_window(800, 600, 1.0);
    let mut now = 0.0;
    let mut used = |ui: &mut Ui, event: Option<Event>| {
        event.into_iter().for_each(|e| ui.event(e));
        now += 0.016;
        ui.invalidate();
        let mut used = false;
        ui.frame(now, |ui| used = ui.is_used());
        used
    };
    let at = |x| Some(Event::PointerMoved(vec2(x, 300.0)));
    assert!(used(&mut ui, at(10.0)) && used(&mut ui, at(11.0)));
    assert!(!used(&mut ui, at(11.0)) && !used(&mut ui, None));
    assert!(used(&mut ui, Some(Event::WheelLines(vec2(0.0, 1.0)))));
    assert!(used(&mut ui, Some(Event::Key(KeyPress::named(NamedKey::ArrowUp)))));
    let up = KeyPress { down: false, ..KeyPress::named(NamedKey::ArrowUp) };
    assert!(!used(&mut ui, Some(Event::Key(up))));
}
