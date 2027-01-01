//! Our name: on its tag over the robot, and as others see it in a match.

use aim_ui::prelude::*;
use ig_items::{Loadout, Slot, item};
use ig_shell::kit::{self, slab, symbols};
use ig_shell::names::{self, NameFont};
use ig_shell::portrait;

use crate::known::color;
use crate::thing::Thing;

/// How it is written with this on.
pub fn written(looks: &Loadout, t: Option<&Thing>) -> (Color, Option<&'static NameFont>) {
    (ink(looks, t), font(looks, t))
}

fn ink(looks: &Loadout, t: Option<&Thing>) -> Color {
    let tried = t.filter(|t| t.slot() == Some(Slot::NameColor)).map_or_else(|| looks.id(Slot::NameColor), |t| &t.id);
    item(tried).and_then(|i| i.look.get("color")?.as_str()).map_or(kit::CREAM, color)
}

fn font(looks: &Loadout, t: Option<&Thing>) -> Option<&'static NameFont> {
    let tried = t.filter(|t| t.slot() == Some(Slot::NameFont));
    tried.map_or_else(|| names::font_of(looks), |t| names::font(&t.id))
}

/// True: it was pressed.
pub fn tag(ui: &mut Ui, edge: f32, name: &str, (ink, font): (Color, Option<&'static NameFont>)) -> bool {
    let mut pressed = false;
    row().at(edge, 158.0).width(406.0).justify(Justify::Center).show(ui, |ui| {
        let one = slab("").key("tag").pads(16.0, 0.0, 13.0, 0.0).min_height(50.0);
        let one = one.holding(ui, |ui, cloth| {
            let style = names::style(&mut ui.res.text, name, font, kit::LABEL_L);
            line(name, style).color(ink).show(ui);
            block().margin_left(5.0).show(ui, |ui| _ = icon(symbols::PENCIL.0[0], 20.0).color(cloth.ink).show(ui));
        });
        pressed = one.clicked;
    });
    pressed
}

/// The railgun between who shot and who was hit: `src/screens/KillGun.tsx`.
const GUN: Icon = Icon::new(
    "kill-gun",
    r#"<svg viewBox="0 0 138 38"><path fill-rule="evenodd" d="M0 4h6v1h13V3.500h50V13h6.500v9.500H60V17H45.500L39.500 38H27l5.500-21H26L6 21.500V26H0zM6 10v6.500l15-3.300V10z"/><path d="M71 6h8.500V.5H86V6h3.500V.5H96V6h3.500V.5h6.500V6h3.500V.5h6.500V6h4V3h18v3.500h-6.500v6H138V16h-18v-3h-4v5.500h-6.500V13H106v5.500h-6.500V13H96v5.500h-6.500V13H86v5.500h-6.500V13H71z"/></svg>"#,
);

/// Our robot in the street, with our name as others see it.
pub fn in_match(ui: &mut Ui, name: &str, worn: &Loadout, (ink, font): (Color, Option<&'static NameFont>)) {
    let style = TextStyle { line_height: 1.2, ..kit::LABEL };
    let own = names::style(&mut ui.res.text, name, font, style);
    let el = block().size(772.0, 212.0).margin_top(20.0).rigid().corners(kit::ROUND).clip();
    el.show(ui, |ui| {
        ui.canvas(block().cover(), |p, size| {
            let street = p.res.images.get("career/street");
            let wide = 1.12 * size.x;
            p.image(street, rect(-0.06 * size.x, -0.46 * size.y, wide, wide * 800.0 / 1760.0), Corners::SQUARE, 1.0);
            let you = p.res.images.get(&portrait::robot(name, worn, "career/them", None, -0.35, 460));
            let (w, h) = p.res.images.size(you);
            let high = 168.0 * h as f32 / w.max(1) as f32;
            p.image(you, rect(size.x / 2.0 - 0.56 * 168.0, 56.0, 168.0, high), Corners::SQUARE, 1.0);
        });
        row().at(0.51 * 772.0 - 200.0, 18.0).width(400.0).justify(Justify::Center).show(ui, |ui| {
            kit::on_picture(name, own).color(ink).show(ui);
        });
        row().inset(Len::Auto, 18.0, 18.0, Len::Auto).gap(12.0).show(ui, |ui| {
            kit::on_picture(name, own).color(ink).show(ui);
            ui.canvas(block().size(69.0, 19.0), |p, size| p.icon(GUN, size.to_rect(), kit::CREAM));
            kit::on_picture("Kettle", style).show(ui);
        });
    });
}
