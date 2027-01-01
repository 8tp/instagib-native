//! A text field of one line, or of several: caret, selection, clipboard and input methods.

use super::basic::{icon, keycap, sweep_line};
use super::text::line;
use crate::draw::{Icon, Painter};
use crate::geom::{Corners, Rect, Vec2, rect, vec2};
use crate::icons;
use crate::input::{Cue, KeyPress, NamedKey};
use crate::text::{Lang, TextStyle, properties};
use crate::theme;
use crate::ui::Ui;
use crate::ui::id::Id;
use crate::ui::layout::{Align, Layoutable, Len};
use crate::ui::node::{El, Flags, Widget, block, col, row};
use crate::ui::respond::Response;
use parley::{Affinity, Cursor, PlainEditor, PlainEditorDriver, Selection};
use std::panic::Location;

/// Half a period of the caret's blink.
const BLINK: f64 = 0.53;
/// A click may move this far, in logical pixels, before it is a drag.
const SLIP: f32 = 3.0;

/// Over and under the text of a field with several lines.
const LINES_PAD: f32 = 11.0;

/// What a field remembers. It lives in the UI's memory under the field's id.
struct Editing {
    editor: PlainEditor<u8>,
    style: TextStyle,
    lang: Lang,
    /// How far a long text is pushed out: to the left, or up where there are several lines.
    scroll: Vec2,
    /// The caret stays solid for a moment after this.
    touched: f64,
    had_focus: bool,
    /// The press that is down came into a `whole` field and has not moved yet.
    entering: bool,
}

impl Editing {
    fn new(style: TextStyle, lang: Lang) -> Editing {
        let mut editor = PlainEditor::new(style.size);
        editor.set_quantize(false);
        for p in properties(style, lang, lang == Lang::Ja) {
            editor.edit_styles().insert(p);
        }
        Editing {
            editor,
            style,
            lang,
            scroll: Vec2::ZERO,
            touched: 0.0,
            had_focus: false,
            entering: false,
        }
    }
}

#[derive(Default)]
struct Slot(Option<Box<Editing>>);

/// `field(&mut query).placeholder("Search").icon(icons::SEARCH).keycap("/").show(ui)`
pub struct Field<'a> {
    el: El,
    value: &'a mut String,
    placeholder: &'a str,
    placeholder_style: Option<TextStyle>,
    icon: Option<Icon>,
    keycap: Option<&'a str>,
    error: Option<&'a str>,
    style: TextStyle,
    accept: fn(char) -> bool,
    max_chars: usize,
    disabled: bool,
    loading: bool,
    clearable: bool,
    catches: bool,
    right: bool,
    whole: bool,
    lines: Option<f32>,
}

pub struct FieldResponse {
    pub id: Id,
    pub changed: bool,
    /// Enter was pressed, with Ctrl or Cmd where there are several lines.
    pub submitted: bool,
    pub focused: bool,
}

pub fn field(value: &mut String) -> Field<'_> {
    Field {
        el: row().height(theme::CONTROL_H).gap(10.0).pad_x(14.0),
        value,
        placeholder: "",
        placeholder_style: None,
        icon: None,
        keycap: None,
        error: None,
        style: theme::BODY.size(15.5),
        accept: |_| true,
        max_chars: 200,
        disabled: false,
        loading: false,
        clearable: true,
        catches: false,
        right: false,
        whole: false,
        lines: None,
    }
}

impl Widget for Field<'_> {
    fn el_mut(&mut self) -> &mut El {
        &mut self.el
    }
}

impl<'a> Field<'a> {
    pub fn placeholder(mut self, words: &'a str) -> Self {
        self.placeholder = words;
        self
    }
    pub fn icon(mut self, i: Icon) -> Self {
        self.icon = Some(i);
        self
    }
    /// For words in a field that is styled for codes.
    pub fn placeholder_style(mut self, s: TextStyle) -> Self {
        self.placeholder_style = Some(s);
        self
    }
    /// The key that leads here, shown while the field is empty and idle.
    pub fn keycap(mut self, key: &'a str) -> Self {
        self.keycap = Some(key).filter(|k| !k.is_empty());
        self
    }
    /// One line under the field, with a hot edge. No words: the edge alone.
    pub fn error(mut self, words: Option<&'a str>) -> Self {
        self.error = words;
        self
    }
    pub fn style(mut self, s: TextStyle) -> Self {
        self.style = s;
        self
    }
    /// Which characters may be typed or pasted.
    pub fn accept(mut self, f: fn(char) -> bool) -> Self {
        self.accept = f;
        self
    }
    pub fn max_chars(mut self, n: usize) -> Self {
        self.max_chars = n;
        self
    }
    pub fn disabled(mut self, yes: bool) -> Self {
        self.disabled = yes;
        self
    }
    pub fn loading(mut self, yes: bool) -> Self {
        self.loading = yes;
        self
    }
    /// Without the cross that empties it.
    pub fn plain(mut self) -> Self {
        self.clearable = false;
        self
    }

    /// Text at the right edge, for numbers.
    pub fn right(mut self) -> Self {
        self.right = true;
        self
    }
    /// All of it is selected when the field is entered, so that typing replaces it.
    pub fn whole(mut self) -> Self {
        self.whole = true;
        self
    }
    /// Room for so many lines, which break at the edge. Enter begins the next one, and Ctrl or Cmd
    /// with Enter submits.
    pub fn lines(mut self, n: usize) -> Self {
        let line = self.style.size * self.style.line_height;
        self.lines = Some(line);
        self.el = self
            .el
            .height(line * n as f32 + 2.0 * LINES_PAD)
            .align(Align::Start)
            .pad_y(LINES_PAD);
        self
    }
    /// Typing anywhere on the screen lands here while no other field is in use.
    pub fn catch_typing(mut self) -> Self {
        self.catches = true;
        self
    }

    #[track_caller]
    pub fn show(self, ui: &mut Ui) -> FieldResponse {
        let id = self.el.resolve_id(ui, Location::caller());
        let mut out = FieldResponse {
            id,
            changed: false,
            submitted: false,
            focused: false,
        };
        let mut state = self.open_state(ui, id);
        if (self.catches && ui.loose_text())
            || (!self.disabled && ui.focus != Some(id) && ui.takes_enter())
        {
            ui.set_focus_quietly(Some(id));
        }
        let flags = Flags {
            typing: true,
            ..Flags::default()
        };
        let r = ui.respond(id, flags);
        out.focused = r.focused && !self.disabled;
        let had_focus = std::mem::replace(&mut state.had_focus, out.focused);
        let entered = out.focused && !had_focus;
        if self.whole && entered {
            drive(ui, &mut state.editor).select_all();
        }
        if out.focused {
            self.edit(ui, id, &mut state, &mut out);
        }
        if !self.disabled {
            self.point(ui, id, &r, &mut state, entered || !out.focused);
        }
        if out.changed {
            state.editor.text().to_string().clone_into(self.value);
        }
        if let Some(words) = self.error.filter(|w| !w.is_empty()) {
            col().gap(6.0).show(ui, |ui| {
                self.draw(ui, id, &r, &mut state, &mut out);
                line(words, theme::LABEL).color(theme::hot()).show(ui);
            });
        } else {
            self.draw(ui, id, &r, &mut state, &mut out);
        }
        ui.memory::<Slot>(id).0 = Some(state);
        out
    }

    fn open_state(&self, ui: &mut Ui, id: Id) -> Box<Editing> {
        let lang = ui.lang();
        let kept = ui
            .memory::<Slot>(id)
            .0
            .take()
            .filter(|s| s.style == self.style && s.lang == lang);
        let mut s = kept.unwrap_or_else(|| Box::new(Editing::new(self.style, lang)));
        if !s.editor.is_composing() && s.editor.raw_text() != self.value.as_str() {
            s.editor.set_text(self.value);
        }
        s
    }

    // --- input

    fn edit(&self, ui: &mut Ui, id: Id, s: &mut Editing, out: &mut FieldResponse) {
        let before = s.editor.generation();
        if let Some((words, caret)) = ui.moment.ime.take() {
            let mut d = drive(ui, &mut s.editor);
            if words.is_empty() {
                d.clear_compose()
            } else {
                d.set_compose(&words, caret)
            }
            ui.again = true;
        }
        if let Some(words) = ui.moment.text.take() {
            self.insert(ui, s, &words);
            ui.cue(Cue::Type);
            out.changed = true;
            ui.again = true;
        }
        self.edit_by_key(ui, id, s, out);
        if s.editor.generation() != before {
            s.touched = ui.now();
        }
    }

    fn insert(&self, ui: &mut Ui, s: &mut Editing, words: &str) {
        let selected = s.editor.selected_text().map_or(0, |t| t.chars().count());
        drive(ui, &mut s.editor).clear_compose();
        let room = (self.max_chars + selected).saturating_sub(s.editor.raw_text().chars().count());
        let clean: String = words
            .chars()
            .map(|c| {
                if (c == '\n' && self.lines.is_none()) || c == '\t' {
                    ' '
                } else {
                    c
                }
            })
            .filter(|c| *c == '\n' || !c.is_control() && (self.accept)(*c))
            .take(room)
            .collect();
        if !clean.is_empty() {
            drive(ui, &mut s.editor).insert_or_replace_selection(&clean);
        }
    }

    fn edit_by_key(&self, ui: &mut Ui, id: Id, s: &mut Editing, out: &mut FieldResponse) {
        let pad = ui.moment.from_pad;
        let Some(k) = ui.moment.key.clone() else {
            return;
        };
        let taken = if s.editor.is_composing() {
            // The input method owns every key while it composes.
            true
        } else if k.is(NamedKey::Enter) && self.lines.is_some() && !k.command() && !pad {
            self.insert(ui, s, "\n");
            out.changed = true;
            true
        } else if k.command() && !(k.is(NamedKey::Enter) && self.lines.is_some()) {
            self.command(ui, s, &k, out)
        } else if k.is(NamedKey::Enter) {
            out.submitted = true;
            true
        } else if k.is(NamedKey::Escape) {
            if self.value.is_empty() || !self.clearable {
                false
            } else {
                s.editor.set_text("");
                out.changed = true;
                true
            }
        } else if k.is(NamedKey::Backspace) || k.is(NamedKey::Delete) {
            erase(ui, s, &k);
            out.changed = true;
            true
        } else {
            !pad && (self.lines.is_some() && move_line(ui, s, &k) || move_caret(ui, s, &k))
        };
        if taken {
            ui.moment.key = None;
            ui.again = true;
        } else if k.is(NamedKey::Escape) && ui.focus == Some(id) {
            ui.release_focus();
            ui.moment.key = None;
        }
    }

    /// Select all, copy, cut and paste.
    fn command(&self, ui: &mut Ui, s: &mut Editing, k: &KeyPress, out: &mut FieldResponse) -> bool {
        let copy = |ui: &mut Ui, s: &Editing| {
            s.editor.selected_text().is_some_and(|t| ui.clipboard.set(t.to_owned()))
        };
        if k.letter("a") {
            drive(ui, &mut s.editor).select_all();
        } else if k.letter("c") {
            copy(ui, s);
        } else if k.letter("x") {
            // Nothing goes that is nowhere else.
            if copy(ui, s) {
                drive(ui, &mut s.editor).delete_selection();
                out.changed = true;
            }
        } else if k.letter("v") {
            let Some(words) = ui.clipboard.get() else {
                return true;
            };
            self.insert(ui, s, &words);
            out.changed = true;
        } else if k.is(NamedKey::Backspace) {
            erase(ui, s, k);
            out.changed = true;
        } else {
            return self.lines.is_some() && move_line(ui, s, k) || move_caret(ui, s, k);
        }
        true
    }

    /// Clicks and drags place the caret and select. The click that enters a `whole` field leaves
    /// all of it selected.
    fn point(&self, ui: &mut Ui, id: Id, r: &Response, s: &mut Editing, enters: bool) {
        let Some(d) = r.drag else { return };
        if d.began {
            s.entering = self.whole && enters;
        }
        if s.entering && (d.pos.x - d.start.x).abs() < SLIP {
            return;
        }
        let text = ui.state_mut(id.child("text")).rect.origin() - r.rect.origin();
        // In a field of one line it does not matter how high the pointer is.
        let high = f32::from(self.lines.is_some());
        let at = |p: Vec2| {
            vec2(
                p.x - text.x + s.scroll.x,
                (p.y - text.y + s.scroll.y) * high,
            )
        };
        let (from, to) = (at(d.start), at(d.pos));
        let starts = std::mem::take(&mut s.entering);
        let double = ui.moment.clicked == Some(id) && ui.moment.double;
        let mut driver = drive(ui, &mut s.editor);
        if double {
            driver.select_word_at_point(to.x, to.y);
        } else if d.began {
            driver.move_to_point(to.x, to.y);
        } else if !d.ended {
            if starts {
                driver.move_to_point(from.x, from.y);
            }
            driver.extend_selection_to_point(to.x, to.y);
        }
        s.touched = ui.now();
    }

    // --- looks

    fn draw(&self, ui: &mut Ui, id: Id, r: &Response, s: &mut Editing, out: &mut FieldResponse) {
        let (width, edge) = match (self.disabled, self.error.is_some(), out.focused) {
            (true, ..) => (0.0, theme::seam()),
            (_, true, _) => (2.0, theme::hot()),
            (_, _, true) => (2.0, theme::signal()),
            _ => (theme::line(), theme::seam_strong()),
        };
        let fill = if (r.hovered || out.focused) && !self.disabled {
            theme::field_focus()
        } else {
            theme::field()
        };
        let fill = ui.animate_color(id.child("fill"), fill, theme::HOVER);
        let mut el = row().id(id).fill(fill).quiet_focus().hoverable();
        el.style = self.el.style;
        if width > 0.0 {
            el = el.edge_bottom(width, edge);
        }
        if !self.disabled {
            el = el.typing().cursor(crate::input::Cursor::Text);
        }
        el.show(ui, |ui| {
            if let Some(i) = self.icon {
                icon(i, 18.0)
                    .color(if out.focused {
                        theme::fg()
                    } else {
                        theme::fg_faint()
                    })
                    .show(ui);
            }
            self.draw_text(ui, id, s, out.focused);
            self.draw_end(ui, s, out);
            if self.loading {
                sweep_line(ui, theme::signal());
            }
        });
    }

    fn draw_text(&self, ui: &mut Ui, id: Id, s: &mut Editing, focused: bool) {
        let height = self
            .lines
            .map_or(Len::Px(self.style.size * self.style.line_height), |_| {
                Len::Pct(100.0)
            });
        let ink = if self.disabled {
            theme::fg_off()
        } else {
            theme::fg()
        };
        let blink = ((ui.now() - s.touched) / BLINK) as i64;
        let caret_on = focused && blink % 2 == 0;
        if focused {
            ui.wake_at(s.touched + (blink + 1) as f64 * BLINK);
        }
        if self.lines.is_some() {
            // As wide as it was drawn last; a new width comes one frame later.
            let wide = ui.state_mut(id.child("text")).rect.w;
            if wide > 2.0 {
                s.editor.set_width(Some(wide - 2.0));
            }
        }
        drive(ui, &mut s.editor).refresh_layout();
        let el = block().id(id.child("text")).grow(1.0).height(height);
        let view = ui.canvas(el, |p, size| {
            let caret = s.editor.cursor_geometry(2.0).map(to_rect);
            let width = s.editor.try_layout().map_or(0.0, |l| l.full_width());
            if self.right && width + 2.0 <= size.x {
                s.scroll.x = width + 2.0 - size.x;
            } else if let (Some(c), Some(line)) = (caret, self.lines) {
                let high = s.editor.try_layout().map_or(0.0, |l| l.height());
                keep_in_view(&mut s.scroll.y, (c.y, line), size.y, high);
            } else if let Some(c) = caret {
                keep_in_view(&mut s.scroll.x, (c.x, 2.0), size.x, width + 2.0);
            }
            // Room on both sides, so the caret is whole at either end.
            p.clipped(
                rect(-1.0, 0.0, size.x + 2.0, size.y),
                Corners::SQUARE,
                |p| {
                    if s.editor.raw_text().is_empty() && !self.placeholder.is_empty() {
                        let style = self.placeholder_style.unwrap_or(self.style);
                        p.text(self.placeholder, style, Vec2::ZERO, theme::fg_faint());
                    }
                    draw_layout(p, s, focused, ink);
                    if let Some(c) = caret.filter(|_| caret_on) {
                        p.fill(c.translate(-s.scroll), theme::signal());
                    }
                },
            );
        });
        if focused {
            let area = to_rect(s.editor.ime_cursor_area()).translate(view.rect.origin() - s.scroll);
            ui.output.ime = Some(area.scale(ui.scale));
        }
    }

    /// The cross that empties the field, or the key that leads to it.
    fn draw_end(&self, ui: &mut Ui, s: &mut Editing, out: &mut FieldResponse) {
        if self.disabled {
            return;
        }
        if !s.editor.raw_text().is_empty() && self.clearable {
            let el = row()
                .size(24.0, Len::Pct(100.0))
                .center()
                .rigid()
                .clickable_only();
            let r = el.show(ui, |ui| {
                icon(icons::X, 14.0).color(theme::fg_dim()).show(ui);
            });
            if r.clicked {
                self.clear(ui, s, out);
            }
        } else if let Some(k) = self
            .keycap
            .filter(|_| !out.focused && s.editor.raw_text().is_empty())
        {
            keycap(ui, k);
        }
    }

    fn clear(&self, ui: &mut Ui, s: &mut Editing, out: &mut FieldResponse) {
        s.editor.set_text("");
        ui.focus = Some(out.id);
        out.changed = true;
    }
}

impl Ui {
    /// An input method is putting a word together in this field: the keys are its own.
    pub fn composing(&mut self, id: Id) -> bool {
        self.memory::<Slot>(id)
            .0
            .as_ref()
            .is_some_and(|s| s.editor.is_composing())
    }

    /// What is in this field by now.
    pub fn written_in(&mut self, id: Id) -> String {
        let slot = self.memory::<Slot>(id).0.as_ref();
        slot.map_or_else(String::new, |s| s.editor.raw_text().to_owned())
    }

    /// The field holds `words` from now on, with the caret after them.
    pub fn refill(&mut self, id: Id, words: &str) {
        let Some(mut s) = self.memory::<Slot>(id).0.take() else {
            return;
        };
        s.editor.set_text(words);
        drive(self, &mut s.editor).move_to_text_end();
        self.memory::<Slot>(id).0 = Some(s);
    }
}

fn drive<'a>(ui: &'a mut Ui, editor: &'a mut PlainEditor<u8>) -> PlainEditorDriver<'a, u8> {
    let t = &mut ui.res.text;
    editor.driver(&mut t.fonts, &mut t.layouts)
}

fn erase(ui: &mut Ui, s: &mut Editing, k: &KeyPress) {
    let (back, word, line) = (
        k.is(NamedKey::Backspace),
        k.by_word(),
        k.command() && cfg!(target_os = "macos"),
    );
    let mut d = drive(ui, &mut s.editor);
    match (back, word, line) {
        (true, _, true) => {
            d.select_to_line_start();
            d.delete_selection();
        }
        (true, true, _) => d.backdelete_word(),
        (true, ..) => d.backdelete(),
        (false, true, _) => d.delete_word(),
        (false, ..) => d.delete(),
    }
}

/// Returns false for keys that don't move a caret within one line.
fn move_caret(ui: &mut Ui, s: &mut Editing, k: &KeyPress) -> bool {
    let to_end = k.command() && cfg!(target_os = "macos");
    let (shift, word) = (k.shift(), k.by_word());
    let mut d = drive(ui, &mut s.editor);
    if k.is(NamedKey::ArrowLeft) || k.is(NamedKey::Home) {
        match (shift, word, to_end || k.is(NamedKey::Home)) {
            (true, _, true) => d.select_to_line_start(),
            (false, _, true) => d.move_to_line_start(),
            (true, true, _) => d.select_word_left(),
            (false, true, _) => d.move_word_left(),
            (true, ..) => d.select_left(),
            _ => d.move_left(),
        }
    } else if k.is(NamedKey::ArrowRight) || k.is(NamedKey::End) {
        match (shift, word, to_end || k.is(NamedKey::End)) {
            (true, _, true) => d.select_to_line_end(),
            (false, _, true) => d.move_to_line_end(),
            (true, true, _) => d.select_word_right(),
            (false, true, _) => d.move_word_right(),
            (true, ..) => d.select_right(),
            _ => d.move_right(),
        }
    } else {
        return false;
    }
    true
}

/// Up and down, where there are several lines.
fn move_line(ui: &mut Ui, s: &mut Editing, k: &KeyPress) -> bool {
    let (up, all) = (k.is(NamedKey::ArrowUp), k.command());
    if !up && !k.is(NamedKey::ArrowDown) {
        return false;
    }
    let mut d = drive(ui, &mut s.editor);
    match (up, all, k.shift()) {
        (true, true, true) => d.select_to_text_start(),
        (true, true, false) => d.move_to_text_start(),
        (true, false, true) => d.select_up(),
        (true, false, false) => d.move_up(),
        (false, true, true) => d.select_to_text_end(),
        (false, true, false) => d.move_to_text_end(),
        (false, false, true) => d.select_down(),
        (false, false, false) => d.move_down(),
    }
    true
}

/// `caret`: where it begins and how long it is, along the way the text is pushed.
fn keep_in_view(scroll: &mut f32, (caret, long): (f32, f32), view: f32, text: f32) {
    if view <= long {
        return;
    }
    let caret = caret.max(0.0);
    *scroll = scroll
        .clamp((caret + long - view).max(0.0), caret)
        .min((text - view).max(0.0));
}

/// Selection, the string itself, and the underline of text still being composed.
fn draw_layout(p: &mut Painter, s: &Editing, focused: bool, ink: crate::color::Color) {
    let by = -s.scroll;
    if focused {
        s.editor.selection_geometry_with(|b, _| {
            p.fill(to_rect(b).translate(by), theme::signal().alpha(0.26));
        });
    }
    let Some(layout) = s.editor.try_layout() else {
        return;
    };
    let scale = p.scale;
    let wrap = p.res.text.place_layout(layout, scale);
    p.wrap(&wrap, by, ink);
    if let Some(range) = s.editor.raw_compose() {
        let end = |i| Cursor::from_byte_index(layout, i, Affinity::Downstream);
        Selection::new(end(range.start), end(range.end)).geometry_with(layout, |b, _| {
            let b = to_rect(b).translate(by);
            p.fill(rect(b.x, b.bottom() - 2.0, b.w, 1.0), theme::fg());
        });
    }
}

fn to_rect(b: parley::BoundingBox) -> Rect {
    Rect::from_edges(b.x0 as f32, b.y0 as f32, b.x1 as f32, b.y1 as f32)
}
