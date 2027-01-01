# Writing screens with `aim-ui`

A screen is a function that takes the `Ui` and your data. It runs again when something happens
or moves, and not at all otherwise. Between runs the toolkit keeps what lasts: focus, scroll
positions, animations, shaped text.

`use aim_ui::prelude::*;` brings in everything below. This guide came with the engine from
aimperion-native. This game's own screens are in `crates/app/src`, its pieces in `crates/shell/src/kit`;
`instagib --shot out.png --page settings` draws one.

## A small screen

```rust
use aim_ui::prelude::*;

struct Mouse { cm: f32, scale_aim: bool, fire: Option<Bind>, open: bool, saves: u32 }

fn mouse_screen(ui: &mut Ui, m: &mut Mouse) {
    let page = plate().at(40.0, 104.0).width(720.0).pad(24.0).gap(16.0);
    page.enter(Transition::slide(-12.0, 0.0, 160.0)).show(ui, |ui| {
        text("Mouse", theme::HEADING).show(ui);
        col().show(ui, |ui| {
            setting("cm/360").note("How far the mouse travels for one full turn.").show(ui, |ui| {
                slider(&mut m.cm, 5.0..=100.0).step(0.1).width(330.0).show(ui)
            });
            setting("Aim between frames").show(ui, |ui| toggle(ui, &mut m.scale_aim));
            setting("Fire").show(ui, |ui| key_field(ui, block().width(150.0), &mut m.fire, None));
        });
        row().gap(12.0).show(ui, |ui| {
            if button("Save").primary().keycap("Enter").show(ui).clicked || ui.shortcut(NamedKey::Enter) {
                m.saves += 1;
                ui.cue(Cue::Saved);
                toast(ui, Some(icons::CHECK), "Saved");
            }
            m.open |= button("Reset").disabled(m.cm == 37.0, "Nothing to reset.").show(ui).clicked;
            spring(ui);
            number(format_args!("{:.1} cm", m.cm), theme::CELL).color(theme::fg_dim()).show(ui);
        });
    });
    dialog(ui, "reset", &mut m.open, Edge::Right, 420.0, |ui| {
        text("Reset the mouse page?", theme::SUBHEAD).show(ui);
        row().gap(12.0).show(ui, |ui| {
            if button("Reset").hot().show(ui).clicked {
                m.cm = 37.0;
                ui.close();
            }
            if button("Keep it").show(ui).clicked {
                ui.close();
            }
        });
    });
    toasts(ui);
}
# let mut ui = Ui::new(aim_ui::Options { system_fonts: false });
# ui.set_window(1920, 1080, 1.0);
# let mut m = Mouse { cm: 30.0, scale_aim: true, fire: None, open: false, saves: 0 };
# for i in 0..60 { ui.frame(1.0 + i as f64 / 60.0, |ui| mouse_screen(ui, &mut m)); }
# ui.event(Event::Key(aim_ui::input::KeyPress::named(NamedKey::Enter)));
# ui.frame(3.0, |ui| mouse_screen(ui, &mut m));
# assert_eq!(m.saves, 1);
```

## Boxes

- `row()`, `col()`, `grid(&tracks)` and `block()` make an `El`; `.show(ui, |ui| …)` puts
  children in it, `.leaf(ui)` leaves it empty. Both return a `Response`: `clicked`, `hovered`,
  `drag`, `rect` and so on.
- Lengths are logical pixels, `pct(50.0)` or `Len::Auto`. Set sizes hold; a box shrinks only
  after `.min_width(0.0)`. `spring(ui)` fills the space between two children.
- `.at(x, y)`, `.inset(l, t, r, b)` and `.cover()` take a box out of the flow.
- Look: `.fill`, `.cut` (our corner), `.round`, `.border`, `.shadow`, `.glass`, `.opacity`,
  `.clip`, `.rotate`, `.scale`. Colours, sizes and text styles are in `theme`.
- Anything with an unusual shape: `ui.canvas(el, |painter, size| …)`. `effect` draws a quad with
  a shader of its own; `texture` shows a `wgpu` texture.
- `ui.zoomed(k, |ui| …)` builds a part at another size, sharp: player cards, moved and resized
  HUD elements.

**Ids** come from the place in the code. In a loop add `.key(k)`, with something that belongs to
the item and not its position. `.id(Id::global("search"))` names one box so other code can say
`ui.focus(id)`, anchor a popover to it, or read `ui.rect_of(id)`.

## Text and numbers

- `text(s, style)` wraps, `line(s, style)` is one line ending in "…", `spans` mixes styles.
- **A value that changes is a `number(value, style)`.** Its digits are prepared once, so it never
  shapes, rasterises or allocates. Pass `format_args!`, not `format!`. In the HUD add
  `.room_for("0000")`: then the layout is not solved again either. `roll` turns the digits over.

## Lists

`list(count, row_h)` and `table(&COLUMNS, count, row_h)` build only the rows in view, so 10,000
rows cost the same as 20. In a table the n-th child of a row stands in the n-th column.
`.select(&mut Option<usize>)` adds arrows, Page Up and Down, Home and End; `.own(Some(i))` keeps
the player's row at the edge while it is scrolled away; `.headings(&rows, h)` marks headings.

## Input and focus

Tab, arrows and the gamepad work without any code. Hovering moves the focus, the ring shows only
after a key or a gamepad. In a `setting` row the row has the focus and Left, Right and Enter work
its control. `ui.shortcut("/")` or `ui.shortcut(NamedKey::Escape)` is true once per press, and
false while a field or a dialog has the keys. `field(&mut s).catch_typing()` takes letters typed
anywhere on the screen. `.lines(5)` makes a field of several lines: Enter begins the next one, and
Ctrl or Cmd with Enter submits. `disabled(true, "why")` plays the deny cue and shows the reason.

`dialog` and `popover` hold the input while they are open and give the focus back after. Escape, a
press outside and `ui.close()` from the inside close them.

A settings desk is made of `desk_row(name).tip(..).mark(..).back(..).show(ui, |ui| ..)` with a small
control at the right: `dial`, `small_toggle`, `swatch`, `chooser`, `nine_points`, `key_cap`, or
`segmented(..).small()`. The row has the focus. A `chooser` also stands alone, and Enter opens it;
`held` gives any other control a box that has the focus for it.

A box that can be pressed: `.clickable()` with the mouse and by keys, `.clickable_only()` with the
mouse. `.passed_by()` keeps the arrows and Tab from stopping there while code can still focus it;
`.no_focus()` keeps the focus away altogether. `.leaves_enter()` gives Enter to the page and keeps
Space, for a list of ticks with one button.

`ui.float(key, level, place, modal, f)` draws over everything else. A modal one keeps the mouse, the
keys and typed letters from all that is below.

## Themes

`ui.set_theme` takes the theme in use, and the next frame is drawn in it. Colours, the corner cut,
line weight, row heights and the width of numerals are functions in `theme` (`theme::fg()`,
`theme::cut_plate()`), never constants: `tests/theme.rs` fails on a colour written out in `aim-ui` or
`aim-screens`, but for the fixed ones such as the medals.

## Motion

`ui.animate(id, target, motion)` moves any number, colour or point there and returns where it is
now. On a box: `.enter(t)` and `.exit(t)` (it stays on screen until it has left; the last picture
of it is kept for you), `.glide(m)` when its place changes, `.shared("card", m)` when it turns up
elsewhere under the same key. Stagger with `.delay(ms)`. With `ui.set_reduced_motion(true)`
movement becomes fades; screens need not check.

## Plugging it in

```rust,no_run
use aim_ui::{Options, Renderer, Ui, prelude::*};
# struct App; fn view(_: &mut Ui, _: &mut App) {}
# fn doc(device: &wgpu::Device, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder,
#        target: &wgpu::TextureView, size: (u32, u32), user_scale: f32, now: f64, app: &mut App) {
// Once. The target is 8-bit UNORM holding sRGB values, never an `Srgb` format.
let mut ui = Ui::new(Options { system_fonts: true });
let mut renderer = Renderer::new(device, wgpu::TextureFormat::Bgra8Unorm);

// On resize, or when the player changes the interface scale.
ui.set_window(size.0, size.1, theme::ui_scale(size.1, user_scale));

// Each event, positions in device pixels.
ui.event(Event::PointerMoved(vec2(320.0, 200.0)));

// Each frame. `frame` returns false, in nanoseconds, when nothing changed.
if ui.frame(now, |ui| view(ui, app)) {
    let _ = (ui.output.cursor, ui.output.ime, ui.output.cue);
}
renderer.prepare(device, queue, encoder, &mut ui); // before the pass; submit this encoder
let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
    # color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: target, depth_slice: None,
    #     resolve_target: None, ops: wgpu::Operations::default() })],
    // the scene's own attachment, loaded and not cleared
    ..Default::default()
});
renderer.render(&mut pass);
# }
```

- **Your data changed** without an event (a download, a new HUD value): `ui.invalidate()`.
- **Sleeping** in menus: `ui.next_wake()` is when it wants a frame again.
- **Keys:** `Event::Key` for every press, then `Event::Text` with the typed letters, unless an
  input method took them. The `keyboard-types` names are those of winit, so
  `format!("{code:?}").parse()` converts them; only `Super` is called `Meta`.
- **Input method:** while `output.ime` is `Some(rect)`, allow it and put its window next to that
  rectangle; otherwise turn it off. Send `ImePreedit` and `ImeCommit`.
- **Wheel:** `WheelLines` for notches, which glide; `WheelPixels` for touchpads, which have the
  system's own inertia.
- **Clipboard:** put your own `Clipboard` in `ui.clipboard`. It takes text, and a PNG that other
  programs get as pixels; `picture_is_there` says later whether it did.
- **Pictures:** `picture(key)` asks for a key once. Take the wanted keys from
  `ui.res.images.take_wanted()`, decode on a worker with `ImageData::decode`, hand them in with
  `ui.res.images.set(key, data)` (`None` when it failed) and invalidate.
- **Glass:** run `gpu::Blur` over the scene and give the result to `renderer.set_backdrop`.
  `Reach::pixels` makes it as wide as CSS makes a `blur()` of that many pixels.
- **Before it is needed:** text shaped and letters drawn by one `Ui` can be handed to another.
  `drawn()` on a thread's own `Ui` gives what it has at hand; `make_ready(&mut drawn)` takes over one
  piece and is false when none is left. Both must have the same scale.
- **Into a texture**, for the score on the wall: a second `Ui` and `Renderer` with that texture as
  the target.
- **A lost device:** make a new `Renderer` and call `ui.reset_gpu()`.

## Tests and speed

The toolkit's own tests and examples stayed in aimperion-native; a change to the toolkit belongs there first.
Here, `--shot` shows a screen and `--bench` what a frame costs.
