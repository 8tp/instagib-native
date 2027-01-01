//! The symbols of the web game: solid shapes in the label's colour with one accent.
//! Written by tools/export (pictures) from `src/kit/symbols.tsx`.

use aim_ui::prelude::Icon;

/// One drawing for each accent: on plum, on yellow, on paper, and without one.
#[derive(Clone, Copy)]
pub struct Symbol(pub [Icon; 4]);

pub const AFTER: Symbol = Symbol([
    Icon::new(
        "after-plum",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M3 2v22l15-11z"></path><path fill="#ffc71f" d="M18 2h5v22h-5z"></path></svg>"##,
    ),
    Icon::new(
        "after-yellow",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M3 2v22l15-11z"></path><path fill="#fbf0dc" d="M18 2h5v22h-5z"></path></svg>"##,
    ),
    Icon::new(
        "after-paper",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M3 2v22l15-11z"></path><path fill="#e39a00" d="M18 2h5v22h-5z"></path></svg>"##,
    ),
    Icon::new(
        "after-plain",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M3 2v22l15-11z"></path><path fill="currentColor" d="M18 2h5v22h-5z"></path></svg>"##,
    ),
]);
pub const BACK: Symbol = Symbol([
    Icon::new(
        "back-plum",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill="#ffc71f" d="M16 3v20L4 13z"></path></svg>"##,
    ),
    Icon::new(
        "back-yellow",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill="#fbf0dc" d="M16 3v20L4 13z"></path></svg>"##,
    ),
    Icon::new(
        "back-paper",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill="#e39a00" d="M16 3v20L4 13z"></path></svg>"##,
    ),
    Icon::new(
        "back-plain",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill="currentColor" d="M16 3v20L4 13z"></path></svg>"##,
    ),
]);
pub const BARS: Symbol = Symbol([
    Icon::new(
        "bars-plum",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M1 14h7v10H1zM18 10h7v14h-7z"></path><path fill="#ffc71f" d="M9.500 3h7v21h-7z"></path></svg>"##,
    ),
    Icon::new(
        "bars-yellow",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M1 14h7v10H1zM18 10h7v14h-7z"></path><path fill="#fbf0dc" d="M9.500 3h7v21h-7z"></path></svg>"##,
    ),
    Icon::new(
        "bars-paper",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M1 14h7v10H1zM18 10h7v14h-7z"></path><path fill="#e39a00" d="M9.500 3h7v21h-7z"></path></svg>"##,
    ),
    Icon::new(
        "bars-plain",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M1 14h7v10H1zM18 10h7v14h-7z"></path><path fill="currentColor" d="M9.500 3h7v21h-7z"></path></svg>"##,
    ),
]);
pub const BEAM: Symbol = Symbol([
    Icon::new(
        "beam-plum",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M1 21.500 18 7l3 3.500L4 25z"></path><path fill="#ffc71f" d="m21 0 1.300 3.700L26 5l-3.700 1.300L21 10l-1.300-3.700L16 5l3.700-1.300z"></path></svg>"##,
    ),
    Icon::new(
        "beam-yellow",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M1 21.500 18 7l3 3.500L4 25z"></path><path fill="#fbf0dc" d="m21 0 1.300 3.700L26 5l-3.700 1.300L21 10l-1.300-3.700L16 5l3.700-1.300z"></path></svg>"##,
    ),
    Icon::new(
        "beam-paper",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M1 21.500 18 7l3 3.500L4 25z"></path><path fill="#e39a00" d="m21 0 1.300 3.700L26 5l-3.700 1.300L21 10l-1.300-3.700L16 5l3.700-1.300z"></path></svg>"##,
    ),
    Icon::new(
        "beam-plain",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M1 21.500 18 7l3 3.500L4 25z"></path><path fill="currentColor" d="m21 0 1.300 3.700L26 5l-3.700 1.300L21 10l-1.300-3.700L16 5l3.700-1.300z"></path></svg>"##,
    ),
]);
pub const BEFORE: Symbol = Symbol([
    Icon::new(
        "before-plum",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M23 2v22L8 13z"></path><path fill="#ffc71f" d="M3 2h5v22H3z"></path></svg>"##,
    ),
    Icon::new(
        "before-yellow",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M23 2v22L8 13z"></path><path fill="#fbf0dc" d="M3 2h5v22H3z"></path></svg>"##,
    ),
    Icon::new(
        "before-paper",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M23 2v22L8 13z"></path><path fill="#e39a00" d="M3 2h5v22H3z"></path></svg>"##,
    ),
    Icon::new(
        "before-plain",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M23 2v22L8 13z"></path><path fill="currentColor" d="M3 2h5v22H3z"></path></svg>"##,
    ),
]);
pub const BLOCK: Symbol = Symbol([
    Icon::new(
        "block-plum",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill-rule="evenodd" d="M13 1a12 12 0 1 0 0 24 12 12 0 0 0 0-24zm0 4a8 8 0 1 1 0 16 8 8 0 0 1 0-16z"></path><path fill="#ffc71f" d="M7 10.700h12v4.600H7z"></path></svg>"##,
    ),
    Icon::new(
        "block-yellow",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill-rule="evenodd" d="M13 1a12 12 0 1 0 0 24 12 12 0 0 0 0-24zm0 4a8 8 0 1 1 0 16 8 8 0 0 1 0-16z"></path><path fill="#fbf0dc" d="M7 10.700h12v4.600H7z"></path></svg>"##,
    ),
    Icon::new(
        "block-paper",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill-rule="evenodd" d="M13 1a12 12 0 1 0 0 24 12 12 0 0 0 0-24zm0 4a8 8 0 1 1 0 16 8 8 0 0 1 0-16z"></path><path fill="#e39a00" d="M7 10.700h12v4.600H7z"></path></svg>"##,
    ),
    Icon::new(
        "block-plain",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill-rule="evenodd" d="M13 1a12 12 0 1 0 0 24 12 12 0 0 0 0-24zm0 4a8 8 0 1 1 0 16 8 8 0 0 1 0-16z"></path><path fill="currentColor" d="M7 10.700h12v4.600H7z"></path></svg>"##,
    ),
]);
pub const BOLT: Symbol = Symbol([
    Icon::new(
        "bolt-plum",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill="#ffc71f" d="M16 1 4 15h7l-2 10 13-15h-7.500z"></path></svg>"##,
    ),
    Icon::new(
        "bolt-yellow",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill="#fbf0dc" d="M16 1 4 15h7l-2 10 13-15h-7.500z"></path></svg>"##,
    ),
    Icon::new(
        "bolt-paper",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill="#e39a00" d="M16 1 4 15h7l-2 10 13-15h-7.500z"></path></svg>"##,
    ),
    Icon::new(
        "bolt-plain",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill="currentColor" d="M16 1 4 15h7l-2 10 13-15h-7.500z"></path></svg>"##,
    ),
]);
pub const BRUSH: Symbol = Symbol([
    Icon::new(
        "brush-plum",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M20.500 1.500 24.500 5.500 13.500 17 9 12.500z"></path><path fill="#ffc71f" d="M7.800 14 12 18.200c.3 4.300-4.500 6.800-10.500 5.300 2.500-1.500 1.500-3.500 2.300-6.300C4.500 14.900 6 14 7.800 14z"></path></svg>"##,
    ),
    Icon::new(
        "brush-yellow",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M20.500 1.500 24.500 5.500 13.500 17 9 12.500z"></path><path fill="#fbf0dc" d="M7.800 14 12 18.200c.3 4.300-4.500 6.800-10.500 5.300 2.500-1.500 1.500-3.500 2.300-6.300C4.500 14.900 6 14 7.800 14z"></path></svg>"##,
    ),
    Icon::new(
        "brush-paper",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M20.500 1.500 24.500 5.500 13.500 17 9 12.500z"></path><path fill="#e39a00" d="M7.800 14 12 18.200c.3 4.300-4.500 6.800-10.500 5.300 2.500-1.500 1.500-3.500 2.300-6.300C4.500 14.900 6 14 7.800 14z"></path></svg>"##,
    ),
    Icon::new(
        "brush-plain",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M20.500 1.500 24.500 5.500 13.500 17 9 12.500z"></path><path fill="currentColor" d="M7.800 14 12 18.200c.3 4.300-4.500 6.800-10.500 5.300 2.500-1.500 1.500-3.500 2.300-6.300C4.500 14.900 6 14 7.800 14z"></path></svg>"##,
    ),
]);
pub const CAR: Symbol = Symbol([
    Icon::new(
        "car-plum",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill-rule="evenodd" d="M6.500 2.500h13l3.200 8H25v10h-2V24h-4.500v-3.500h-11V24H3v-3.500H1v-10h2.300zM8.400 5.700l-1.900 4.800h13l-1.900-4.800z"></path><path fill="#ffc71f" d="M3.500 13h5v3.600h-5zM17.500 13h5v3.600h-5z"></path></svg>"##,
    ),
    Icon::new(
        "car-yellow",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill-rule="evenodd" d="M6.500 2.500h13l3.200 8H25v10h-2V24h-4.500v-3.500h-11V24H3v-3.500H1v-10h2.300zM8.400 5.700l-1.900 4.800h13l-1.900-4.800z"></path><path fill="#fbf0dc" d="M3.500 13h5v3.600h-5zM17.500 13h5v3.600h-5z"></path></svg>"##,
    ),
    Icon::new(
        "car-paper",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill-rule="evenodd" d="M6.500 2.500h13l3.200 8H25v10h-2V24h-4.500v-3.500h-11V24H3v-3.500H1v-10h2.300zM8.400 5.700l-1.900 4.800h13l-1.900-4.800z"></path><path fill="#e39a00" d="M3.500 13h5v3.600h-5zM17.500 13h5v3.600h-5z"></path></svg>"##,
    ),
    Icon::new(
        "car-plain",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill-rule="evenodd" d="M6.500 2.500h13l3.200 8H25v10h-2V24h-4.500v-3.500h-11V24H3v-3.500H1v-10h2.300zM8.400 5.700l-1.900 4.800h13l-1.900-4.800z"></path><path fill="currentColor" d="M3.500 13h5v3.600h-5zM17.500 13h5v3.600h-5z"></path></svg>"##,
    ),
]);
pub const CARD: Symbol = Symbol([
    Icon::new(
        "card-plum",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M1 4h24v12.500H1z"></path><path fill="#ffc71f" d="M1 18h24v4H1z"></path></svg>"##,
    ),
    Icon::new(
        "card-yellow",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M1 4h24v12.500H1z"></path><path fill="#fbf0dc" d="M1 18h24v4H1z"></path></svg>"##,
    ),
    Icon::new(
        "card-paper",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M1 4h24v12.500H1z"></path><path fill="#e39a00" d="M1 18h24v4H1z"></path></svg>"##,
    ),
    Icon::new(
        "card-plain",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M1 4h24v12.500H1z"></path><path fill="currentColor" d="M1 18h24v4H1z"></path></svg>"##,
    ),
]);
pub const CHAT: Symbol = Symbol([
    Icon::new(
        "chat-plum",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M1 3h24v15H12l-6 6v-6H1z"></path><path fill="#ffc71f" d="M5.500 8.500h15v3.500h-15z"></path></svg>"##,
    ),
    Icon::new(
        "chat-yellow",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M1 3h24v15H12l-6 6v-6H1z"></path><path fill="#fbf0dc" d="M5.500 8.500h15v3.500h-15z"></path></svg>"##,
    ),
    Icon::new(
        "chat-paper",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M1 3h24v15H12l-6 6v-6H1z"></path><path fill="#e39a00" d="M5.500 8.500h15v3.500h-15z"></path></svg>"##,
    ),
    Icon::new(
        "chat-plain",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M1 3h24v15H12l-6 6v-6H1z"></path><path fill="currentColor" d="M5.500 8.500h15v3.500h-15z"></path></svg>"##,
    ),
]);
pub const CHECK: Symbol = Symbol([
    Icon::new(
        "check-plum",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M10 22 1.500 13.500l3.700-3.700L10 14.500 21 3.500l3.700 3.700z"></path></svg>"##,
    ),
    Icon::new(
        "check-yellow",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M10 22 1.500 13.500l3.700-3.700L10 14.500 21 3.500l3.700 3.700z"></path></svg>"##,
    ),
    Icon::new(
        "check-paper",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M10 22 1.500 13.500l3.700-3.700L10 14.500 21 3.500l3.700 3.700z"></path></svg>"##,
    ),
    Icon::new(
        "check-plain",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M10 22 1.500 13.500l3.700-3.700L10 14.500 21 3.500l3.700 3.700z"></path></svg>"##,
    ),
]);
pub const CLOSE: Symbol = Symbol([
    Icon::new(
        "close-plum",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M5.800 2.600 13 9.800l7.200-7.200 3.200 3.200-7.200 7.200 7.200 7.200-3.200 3.200-7.200-7.200-7.200 7.200-3.200-3.200L9.800 13 2.600 5.800z"></path></svg>"##,
    ),
    Icon::new(
        "close-yellow",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M5.800 2.600 13 9.800l7.200-7.200 3.200 3.200-7.200 7.200 7.200 7.200-3.200 3.200-7.200-7.200-7.200 7.200-3.200-3.200L9.800 13 2.600 5.800z"></path></svg>"##,
    ),
    Icon::new(
        "close-paper",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M5.800 2.600 13 9.800l7.200-7.200 3.200 3.200-7.200 7.200 7.200 7.200-3.200 3.200-7.200-7.200-7.200 7.200-3.200-3.200L9.800 13 2.600 5.800z"></path></svg>"##,
    ),
    Icon::new(
        "close-plain",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M5.800 2.600 13 9.800l7.200-7.200 3.200 3.200-7.200 7.200 7.200 7.200-3.200 3.200-7.200-7.200-7.200 7.200-3.200-3.200L9.800 13 2.600 5.800z"></path></svg>"##,
    ),
]);
pub const COPY: Symbol = Symbol([
    Icon::new(
        "copy-plum",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M2 2h15v4H7v13H2z"></path><path fill="#ffc71f" d="M9 8h15v17H9z"></path></svg>"##,
    ),
    Icon::new(
        "copy-yellow",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M2 2h15v4H7v13H2z"></path><path fill="#fbf0dc" d="M9 8h15v17H9z"></path></svg>"##,
    ),
    Icon::new(
        "copy-paper",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M2 2h15v4H7v13H2z"></path><path fill="#e39a00" d="M9 8h15v17H9z"></path></svg>"##,
    ),
    Icon::new(
        "copy-plain",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M2 2h15v4H7v13H2z"></path><path fill="currentColor" d="M9 8h15v17H9z"></path></svg>"##,
    ),
]);
pub const CRATE: Symbol = Symbol([
    Icon::new(
        "crate-plum",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M2 11.500h22V23H2z"></path><path d="M4.500 4h17L24 9.700H2z"></path><path fill="#ffc71f" d="M10 8.500h6v7h-6z"></path></svg>"##,
    ),
    Icon::new(
        "crate-yellow",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M2 11.500h22V23H2z"></path><path d="M4.500 4h17L24 9.700H2z"></path><path fill="#fbf0dc" d="M10 8.500h6v7h-6z"></path></svg>"##,
    ),
    Icon::new(
        "crate-paper",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M2 11.500h22V23H2z"></path><path d="M4.500 4h17L24 9.700H2z"></path><path fill="#e39a00" d="M10 8.500h6v7h-6z"></path></svg>"##,
    ),
    Icon::new(
        "crate-plain",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M2 11.500h22V23H2z"></path><path d="M4.500 4h17L24 9.700H2z"></path><path fill="currentColor" d="M10 8.500h6v7h-6z"></path></svg>"##,
    ),
]);
pub const CROSS: Symbol = Symbol([
    Icon::new(
        "cross-plum",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M11.200 1h3.600v7h-3.600zM11.200 18h3.600v7h-3.600zM1 11.200h7v3.600H1zM18 11.200h7v3.600h-7z"></path><path fill="#ffc71f" d="M11 11h4v4h-4z"></path></svg>"##,
    ),
    Icon::new(
        "cross-yellow",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M11.200 1h3.600v7h-3.600zM11.200 18h3.600v7h-3.600zM1 11.200h7v3.600H1zM18 11.200h7v3.600h-7z"></path><path fill="#fbf0dc" d="M11 11h4v4h-4z"></path></svg>"##,
    ),
    Icon::new(
        "cross-paper",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M11.200 1h3.600v7h-3.600zM11.200 18h3.600v7h-3.600zM1 11.200h7v3.600H1zM18 11.200h7v3.600h-7z"></path><path fill="#e39a00" d="M11 11h4v4h-4z"></path></svg>"##,
    ),
    Icon::new(
        "cross-plain",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M11.200 1h3.600v7h-3.600zM11.200 18h3.600v7h-3.600zM1 11.200h7v3.600H1zM18 11.200h7v3.600h-7z"></path><path fill="currentColor" d="M11 11h4v4h-4z"></path></svg>"##,
    ),
]);
pub const CROWN: Symbol = Symbol([
    Icon::new(
        "crown-plum",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M2 6l5.500 5L13 2l5.500 9L24 6l-2 12H4z"></path><path fill="#ffc71f" d="M4 20h18v4H4z"></path></svg>"##,
    ),
    Icon::new(
        "crown-yellow",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M2 6l5.500 5L13 2l5.500 9L24 6l-2 12H4z"></path><path fill="#fbf0dc" d="M4 20h18v4H4z"></path></svg>"##,
    ),
    Icon::new(
        "crown-paper",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M2 6l5.500 5L13 2l5.500 9L24 6l-2 12H4z"></path><path fill="#e39a00" d="M4 20h18v4H4z"></path></svg>"##,
    ),
    Icon::new(
        "crown-plain",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M2 6l5.500 5L13 2l5.500 9L24 6l-2 12H4z"></path><path fill="currentColor" d="M4 20h18v4H4z"></path></svg>"##,
    ),
]);
pub const DICE: Symbol = Symbol([
    Icon::new(
        "dice-plum",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill-rule="evenodd" d="M3 3h20v20H3zm4 4v4h4V7zm8 8v4h4v-4z"></path><path fill="#ffc71f" d="M11 11h4v4h-4z"></path></svg>"##,
    ),
    Icon::new(
        "dice-yellow",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill-rule="evenodd" d="M3 3h20v20H3zm4 4v4h4V7zm8 8v4h4v-4z"></path><path fill="#fbf0dc" d="M11 11h4v4h-4z"></path></svg>"##,
    ),
    Icon::new(
        "dice-paper",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill-rule="evenodd" d="M3 3h20v20H3zm4 4v4h4V7zm8 8v4h4v-4z"></path><path fill="#e39a00" d="M11 11h4v4h-4z"></path></svg>"##,
    ),
    Icon::new(
        "dice-plain",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill-rule="evenodd" d="M3 3h20v20H3zm4 4v4h4V7zm8 8v4h4v-4z"></path><path fill="currentColor" d="M11 11h4v4h-4z"></path></svg>"##,
    ),
]);
pub const DOWN: Symbol = Symbol([
    Icon::new(
        "down-plum",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill="#ffc71f" d="M3 8h20L13 20z"></path></svg>"##,
    ),
    Icon::new(
        "down-yellow",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill="#fbf0dc" d="M3 8h20L13 20z"></path></svg>"##,
    ),
    Icon::new(
        "down-paper",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill="#e39a00" d="M3 8h20L13 20z"></path></svg>"##,
    ),
    Icon::new(
        "down-plain",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill="currentColor" d="M3 8h20L13 20z"></path></svg>"##,
    ),
]);
pub const DUEL: Symbol = Symbol([
    Icon::new(
        "duel-plum",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M2 2h5l12.5 12.5-5 5L2 7zM24 2h-5l-4.2 4.2 5 5L24 7zM11.2 9.8 6.5 14.5l5 5 4.7-4.7z"></path><path fill="#ffc71f" d="m17 21 4-4 1.5 1.5-1 1 3 3-2 2-3-3-1 1zM9 21l-4-4-1.5 1.5 1 1-3 3 2 2 3-3 1 1z"></path></svg>"##,
    ),
    Icon::new(
        "duel-yellow",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M2 2h5l12.5 12.5-5 5L2 7zM24 2h-5l-4.2 4.2 5 5L24 7zM11.2 9.8 6.5 14.5l5 5 4.7-4.7z"></path><path fill="#fbf0dc" d="m17 21 4-4 1.5 1.5-1 1 3 3-2 2-3-3-1 1zM9 21l-4-4-1.5 1.5 1 1-3 3 2 2 3-3 1 1z"></path></svg>"##,
    ),
    Icon::new(
        "duel-paper",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M2 2h5l12.5 12.5-5 5L2 7zM24 2h-5l-4.2 4.2 5 5L24 7zM11.2 9.8 6.5 14.5l5 5 4.7-4.7z"></path><path fill="#e39a00" d="m17 21 4-4 1.5 1.5-1 1 3 3-2 2-3-3-1 1zM9 21l-4-4-1.5 1.5 1 1-3 3 2 2 3-3 1 1z"></path></svg>"##,
    ),
    Icon::new(
        "duel-plain",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M2 2h5l12.5 12.5-5 5L2 7zM24 2h-5l-4.2 4.2 5 5L24 7zM11.2 9.8 6.5 14.5l5 5 4.7-4.7z"></path><path fill="currentColor" d="m17 21 4-4 1.5 1.5-1 1 3 3-2 2-3-3-1 1zM9 21l-4-4-1.5 1.5 1 1-3 3 2 2 3-3 1 1z"></path></svg>"##,
    ),
]);
pub const EYE: Symbol = Symbol([
    Icon::new(
        "eye-plum",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill-rule="evenodd" d="M13 5C7 5 2.500 9 .5 13c2 4 6.500 8 12.500 8s10.500-4 12.500-8C23.500 9 19 5 13 5zm0 3a5 5 0 1 1 0 10 5 5 0 0 1 0-10z"></path><circle fill="#ffc71f" cx="13" cy="13" r="3"></circle></svg>"##,
    ),
    Icon::new(
        "eye-yellow",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill-rule="evenodd" d="M13 5C7 5 2.500 9 .5 13c2 4 6.500 8 12.500 8s10.500-4 12.500-8C23.500 9 19 5 13 5zm0 3a5 5 0 1 1 0 10 5 5 0 0 1 0-10z"></path><circle fill="#fbf0dc" cx="13" cy="13" r="3"></circle></svg>"##,
    ),
    Icon::new(
        "eye-paper",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill-rule="evenodd" d="M13 5C7 5 2.500 9 .5 13c2 4 6.500 8 12.500 8s10.500-4 12.500-8C23.500 9 19 5 13 5zm0 3a5 5 0 1 1 0 10 5 5 0 0 1 0-10z"></path><circle fill="#e39a00" cx="13" cy="13" r="3"></circle></svg>"##,
    ),
    Icon::new(
        "eye-plain",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill-rule="evenodd" d="M13 5C7 5 2.500 9 .5 13c2 4 6.500 8 12.500 8s10.500-4 12.500-8C23.500 9 19 5 13 5zm0 3a5 5 0 1 1 0 10 5 5 0 0 1 0-10z"></path><circle fill="currentColor" cx="13" cy="13" r="3"></circle></svg>"##,
    ),
]);
pub const FACE: Symbol = Symbol([
    Icon::new(
        "face-plum",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M1 7h10.500v10H1zM14.500 7H25v10H14.500zM11 9h4v3h-4z"></path><path fill="#ffc71f" d="M3.500 9.500H9v5H3.500zM17 9.500h5.500v5H17z"></path></svg>"##,
    ),
    Icon::new(
        "face-yellow",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M1 7h10.500v10H1zM14.500 7H25v10H14.500zM11 9h4v3h-4z"></path><path fill="#fbf0dc" d="M3.500 9.500H9v5H3.500zM17 9.500h5.500v5H17z"></path></svg>"##,
    ),
    Icon::new(
        "face-paper",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M1 7h10.500v10H1zM14.500 7H25v10H14.500zM11 9h4v3h-4z"></path><path fill="#e39a00" d="M3.500 9.500H9v5H3.500zM17 9.500h5.500v5H17z"></path></svg>"##,
    ),
    Icon::new(
        "face-plain",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M1 7h10.500v10H1zM14.500 7H25v10H14.500zM11 9h4v3h-4z"></path><path fill="currentColor" d="M3.500 9.500H9v5H3.500zM17 9.500h5.500v5H17z"></path></svg>"##,
    ),
]);
pub const FFA: Symbol = Symbol([
    Icon::new(
        "ffa-plum",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M13 0l3 9 9.500 4-9.500 4-3 9-3-9L.5 13 10 9z"></path><circle fill="#ffc71f" cx="13" cy="13" r="3.400"></circle></svg>"##,
    ),
    Icon::new(
        "ffa-yellow",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M13 0l3 9 9.500 4-9.500 4-3 9-3-9L.5 13 10 9z"></path><circle fill="#fbf0dc" cx="13" cy="13" r="3.400"></circle></svg>"##,
    ),
    Icon::new(
        "ffa-paper",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M13 0l3 9 9.500 4-9.500 4-3 9-3-9L.5 13 10 9z"></path><circle fill="#e39a00" cx="13" cy="13" r="3.400"></circle></svg>"##,
    ),
    Icon::new(
        "ffa-plain",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M13 0l3 9 9.500 4-9.500 4-3 9-3-9L.5 13 10 9z"></path><circle fill="currentColor" cx="13" cy="13" r="3.400"></circle></svg>"##,
    ),
]);
pub const FILM: Symbol = Symbol([
    Icon::new(
        "film-plum",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill-rule="evenodd" d="M2 3h22v20H2zm2.500 2.500v3h3v-3zm0 6v3h3v-3zm0 6v3h3v-3zm14-12v3h3v-3zm0 6v3h3v-3zm0 6v3h3v-3z"></path><path fill="#ffc71f" d="M10.500 8.500v9l6-4.500z"></path></svg>"##,
    ),
    Icon::new(
        "film-yellow",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill-rule="evenodd" d="M2 3h22v20H2zm2.500 2.500v3h3v-3zm0 6v3h3v-3zm0 6v3h3v-3zm14-12v3h3v-3zm0 6v3h3v-3zm0 6v3h3v-3z"></path><path fill="#fbf0dc" d="M10.500 8.500v9l6-4.500z"></path></svg>"##,
    ),
    Icon::new(
        "film-paper",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill-rule="evenodd" d="M2 3h22v20H2zm2.500 2.500v3h3v-3zm0 6v3h3v-3zm0 6v3h3v-3zm14-12v3h3v-3zm0 6v3h3v-3zm0 6v3h3v-3z"></path><path fill="#e39a00" d="M10.500 8.500v9l6-4.500z"></path></svg>"##,
    ),
    Icon::new(
        "film-plain",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill-rule="evenodd" d="M2 3h22v20H2zm2.500 2.500v3h3v-3zm0 6v3h3v-3zm0 6v3h3v-3zm14-12v3h3v-3zm0 6v3h3v-3zm0 6v3h3v-3z"></path><path fill="currentColor" d="M10.500 8.500v9l6-4.500z"></path></svg>"##,
    ),
]);
pub const FINISHER: Symbol = Symbol([
    Icon::new(
        "finisher-plum",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill-rule="evenodd" d="m13 0 3 7 7-3.300L19.700 11 26 13l-6.300 3 3.300 7-7-3.300L13 26l-3-6.300L3 23l3.300-7L0 13l6.300-2L3 3.700 10 7z"></path><circle fill="#ffc71f" cx="13" cy="13" r="4.200"></circle></svg>"##,
    ),
    Icon::new(
        "finisher-yellow",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill-rule="evenodd" d="m13 0 3 7 7-3.300L19.700 11 26 13l-6.300 3 3.300 7-7-3.300L13 26l-3-6.300L3 23l3.300-7L0 13l6.300-2L3 3.700 10 7z"></path><circle fill="#fbf0dc" cx="13" cy="13" r="4.200"></circle></svg>"##,
    ),
    Icon::new(
        "finisher-paper",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill-rule="evenodd" d="m13 0 3 7 7-3.300L19.700 11 26 13l-6.300 3 3.300 7-7-3.300L13 26l-3-6.300L3 23l3.300-7L0 13l6.300-2L3 3.700 10 7z"></path><circle fill="#e39a00" cx="13" cy="13" r="4.200"></circle></svg>"##,
    ),
    Icon::new(
        "finisher-plain",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill-rule="evenodd" d="m13 0 3 7 7-3.300L19.700 11 26 13l-6.300 3 3.300 7-7-3.300L13 26l-3-6.300L3 23l3.300-7L0 13l6.300-2L3 3.700 10 7z"></path><circle fill="currentColor" cx="13" cy="13" r="4.200"></circle></svg>"##,
    ),
]);
pub const FLAG: Symbol = Symbol([
    Icon::new(
        "flag-plum",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M4 2h4v22H4z"></path><path fill="#ffc71f" d="M9 3h15l-4 5.500 4 5.500H9z"></path></svg>"##,
    ),
    Icon::new(
        "flag-yellow",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M4 2h4v22H4z"></path><path fill="#fbf0dc" d="M9 3h15l-4 5.500 4 5.500H9z"></path></svg>"##,
    ),
    Icon::new(
        "flag-paper",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M4 2h4v22H4z"></path><path fill="#e39a00" d="M9 3h15l-4 5.500 4 5.500H9z"></path></svg>"##,
    ),
    Icon::new(
        "flag-plain",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M4 2h4v22H4z"></path><path fill="currentColor" d="M9 3h15l-4 5.500 4 5.500H9z"></path></svg>"##,
    ),
]);
pub const FLAME: Symbol = Symbol([
    Icon::new(
        "flame-plum",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path transform="translate(1 1)" fill-rule="evenodd" d="M12.6 1 C13.4 5.6 19.8 8.4 19.8 15 C19.8 19.8 16.4 23 12 23 C7.6 23 4.2 19.8 4.2 15.2 C4.2 11.8 6.2 9.8 7.2 7.2 C8.6 8 9.4 9.2 9.6 10.8 C11.8 8.4 12.8 5 12.6 1Z M12.2 12.6 C12.8 15 15.6 15.6 15.6 18.4 C15.6 20.4 14 21.6 12 21.6 C10 21.6 8.4 20.4 8.4 18.4 C8.4 16.2 11.4 15.4 12.2 12.6Z"></path></svg>"##,
    ),
    Icon::new(
        "flame-yellow",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path transform="translate(1 1)" fill-rule="evenodd" d="M12.6 1 C13.4 5.6 19.8 8.4 19.8 15 C19.8 19.8 16.4 23 12 23 C7.6 23 4.2 19.8 4.2 15.2 C4.2 11.8 6.2 9.8 7.2 7.2 C8.6 8 9.4 9.2 9.6 10.8 C11.8 8.4 12.8 5 12.6 1Z M12.2 12.6 C12.8 15 15.6 15.6 15.6 18.4 C15.6 20.4 14 21.6 12 21.6 C10 21.6 8.4 20.4 8.4 18.4 C8.4 16.2 11.4 15.4 12.2 12.6Z"></path></svg>"##,
    ),
    Icon::new(
        "flame-paper",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path transform="translate(1 1)" fill-rule="evenodd" d="M12.6 1 C13.4 5.6 19.8 8.4 19.8 15 C19.8 19.8 16.4 23 12 23 C7.6 23 4.2 19.8 4.2 15.2 C4.2 11.8 6.2 9.8 7.2 7.2 C8.6 8 9.4 9.2 9.6 10.8 C11.8 8.4 12.8 5 12.6 1Z M12.2 12.6 C12.8 15 15.6 15.6 15.6 18.4 C15.6 20.4 14 21.6 12 21.6 C10 21.6 8.4 20.4 8.4 18.4 C8.4 16.2 11.4 15.4 12.2 12.6Z"></path></svg>"##,
    ),
    Icon::new(
        "flame-plain",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path transform="translate(1 1)" fill-rule="evenodd" d="M12.6 1 C13.4 5.6 19.8 8.4 19.8 15 C19.8 19.8 16.4 23 12 23 C7.6 23 4.2 19.8 4.2 15.2 C4.2 11.8 6.2 9.8 7.2 7.2 C8.6 8 9.4 9.2 9.6 10.8 C11.8 8.4 12.8 5 12.6 1Z M12.2 12.6 C12.8 15 15.6 15.6 15.6 18.4 C15.6 20.4 14 21.6 12 21.6 C10 21.6 8.4 20.4 8.4 18.4 C8.4 16.2 11.4 15.4 12.2 12.6Z"></path></svg>"##,
    ),
]);
pub const GIFT: Symbol = Symbol([
    Icon::new(
        "gift-plum",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M2 8h22v5H2zM3.500 14.500h19V24h-19z"></path><path fill="#ffc71f" d="M11 8h4v16h-4zM13 7.500C8 7.500 6 6 6 4s4.500-2.500 7 2c2.500-4.500 7-4 7-2s-2 3.500-7 3.500z"></path></svg>"##,
    ),
    Icon::new(
        "gift-yellow",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M2 8h22v5H2zM3.500 14.500h19V24h-19z"></path><path fill="#fbf0dc" d="M11 8h4v16h-4zM13 7.500C8 7.500 6 6 6 4s4.500-2.500 7 2c2.500-4.500 7-4 7-2s-2 3.500-7 3.500z"></path></svg>"##,
    ),
    Icon::new(
        "gift-paper",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M2 8h22v5H2zM3.500 14.500h19V24h-19z"></path><path fill="#e39a00" d="M11 8h4v16h-4zM13 7.500C8 7.500 6 6 6 4s4.500-2.500 7 2c2.500-4.500 7-4 7-2s-2 3.500-7 3.500z"></path></svg>"##,
    ),
    Icon::new(
        "gift-plain",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M2 8h22v5H2zM3.500 14.500h19V24h-19z"></path><path fill="currentColor" d="M11 8h4v16h-4zM13 7.500C8 7.500 6 6 6 4s4.500-2.500 7 2c2.500-4.500 7-4 7-2s-2 3.500-7 3.500z"></path></svg>"##,
    ),
]);
pub const GUN: Symbol = Symbol([
    Icon::new(
        "gun-plum",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M1 9h13v7.500H9.500L8 23H3l1.700-6.500H1z"></path><path fill="#ffc71f" d="M15 8.500h2.500v8.500H15zM18.700 8.500h2.500v8.500h-2.500zM22.400 10h2.600v5.500h-2.600z"></path></svg>"##,
    ),
    Icon::new(
        "gun-yellow",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M1 9h13v7.500H9.500L8 23H3l1.700-6.500H1z"></path><path fill="#fbf0dc" d="M15 8.500h2.500v8.500H15zM18.700 8.500h2.500v8.500h-2.500zM22.400 10h2.600v5.500h-2.600z"></path></svg>"##,
    ),
    Icon::new(
        "gun-paper",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M1 9h13v7.500H9.500L8 23H3l1.700-6.500H1z"></path><path fill="#e39a00" d="M15 8.500h2.500v8.500H15zM18.700 8.500h2.500v8.500h-2.500zM22.400 10h2.600v5.500h-2.600z"></path></svg>"##,
    ),
    Icon::new(
        "gun-plain",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M1 9h13v7.500H9.500L8 23H3l1.700-6.500H1z"></path><path fill="currentColor" d="M15 8.500h2.500v8.500H15zM18.700 8.500h2.500v8.500h-2.500zM22.400 10h2.600v5.500h-2.600z"></path></svg>"##,
    ),
]);
pub const HAT: Symbol = Symbol([
    Icon::new(
        "hat-plum",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M7 3h12v9.500H7zM1.500 18.500h23V23h-23z"></path><path fill="#ffc71f" d="M7 13.500h12v4H7z"></path></svg>"##,
    ),
    Icon::new(
        "hat-yellow",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M7 3h12v9.500H7zM1.500 18.500h23V23h-23z"></path><path fill="#fbf0dc" d="M7 13.500h12v4H7z"></path></svg>"##,
    ),
    Icon::new(
        "hat-paper",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M7 3h12v9.500H7zM1.500 18.500h23V23h-23z"></path><path fill="#e39a00" d="M7 13.500h12v4H7z"></path></svg>"##,
    ),
    Icon::new(
        "hat-plain",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M7 3h12v9.500H7zM1.500 18.500h23V23h-23z"></path><path fill="currentColor" d="M7 13.500h12v4H7z"></path></svg>"##,
    ),
]);
pub const HEART: Symbol = Symbol([
    Icon::new(
        "heart-plum",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M13 24.500 3 14.500C-1 10 1.500 2.500 7.500 2.500c2.500 0 4.500 1.300 5.500 3.500 1-2.200 3-3.500 5.500-3.500 6 0 8.500 7.500 4.500 12z"></path></svg>"##,
    ),
    Icon::new(
        "heart-yellow",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M13 24.500 3 14.500C-1 10 1.500 2.500 7.500 2.500c2.500 0 4.500 1.300 5.500 3.500 1-2.200 3-3.500 5.500-3.500 6 0 8.500 7.500 4.500 12z"></path></svg>"##,
    ),
    Icon::new(
        "heart-paper",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M13 24.500 3 14.500C-1 10 1.500 2.500 7.500 2.500c2.500 0 4.500 1.300 5.500 3.500 1-2.200 3-3.500 5.500-3.500 6 0 8.500 7.500 4.500 12z"></path></svg>"##,
    ),
    Icon::new(
        "heart-plain",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M13 24.500 3 14.500C-1 10 1.500 2.500 7.500 2.500c2.500 0 4.500 1.300 5.500 3.500 1-2.200 3-3.500 5.500-3.500 6 0 8.500 7.500 4.500 12z"></path></svg>"##,
    ),
]);
pub const HILL: Symbol = Symbol([
    Icon::new(
        "hill-plum",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M1 24.500 9 13h8l8 11.500z"></path><path fill="#ffc71f" d="M11.500 1h2.700v11h-2.700zM15 1.500h7.500l-2.200 3 2.200 3H15z"></path></svg>"##,
    ),
    Icon::new(
        "hill-yellow",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M1 24.500 9 13h8l8 11.500z"></path><path fill="#fbf0dc" d="M11.500 1h2.700v11h-2.700zM15 1.500h7.500l-2.200 3 2.200 3H15z"></path></svg>"##,
    ),
    Icon::new(
        "hill-paper",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M1 24.500 9 13h8l8 11.500z"></path><path fill="#e39a00" d="M11.500 1h2.700v11h-2.700zM15 1.500h7.500l-2.200 3 2.200 3H15z"></path></svg>"##,
    ),
    Icon::new(
        "hill-plain",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M1 24.500 9 13h8l8 11.500z"></path><path fill="currentColor" d="M11.500 1h2.700v11h-2.700zM15 1.500h7.500l-2.200 3 2.200 3H15z"></path></svg>"##,
    ),
]);
pub const HOME: Symbol = Symbol([
    Icon::new(
        "home-plum",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M13 2 1 12.500h3.500V24h17V12.500H25z"></path><path fill="#ffc71f" d="M10.500 15.500h5V24h-5z"></path></svg>"##,
    ),
    Icon::new(
        "home-yellow",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M13 2 1 12.500h3.500V24h17V12.500H25z"></path><path fill="#fbf0dc" d="M10.500 15.500h5V24h-5z"></path></svg>"##,
    ),
    Icon::new(
        "home-paper",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M13 2 1 12.500h3.500V24h17V12.500H25z"></path><path fill="#e39a00" d="M10.500 15.500h5V24h-5z"></path></svg>"##,
    ),
    Icon::new(
        "home-plain",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M13 2 1 12.500h3.500V24h17V12.500H25z"></path><path fill="currentColor" d="M10.500 15.500h5V24h-5z"></path></svg>"##,
    ),
]);
pub const INTRO: Symbol = Symbol([
    Icon::new(
        "intro-plum",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M8 1h10v3.500l3 3.500H5l3-3.500zM1 21.500h24V25H1z"></path><path fill="#ffc71f" d="M7.500 9.500h11L23 20H3z"></path></svg>"##,
    ),
    Icon::new(
        "intro-yellow",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M8 1h10v3.500l3 3.500H5l3-3.500zM1 21.500h24V25H1z"></path><path fill="#fbf0dc" d="M7.500 9.500h11L23 20H3z"></path></svg>"##,
    ),
    Icon::new(
        "intro-paper",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M8 1h10v3.500l3 3.500H5l3-3.500zM1 21.500h24V25H1z"></path><path fill="#e39a00" d="M7.500 9.500h11L23 20H3z"></path></svg>"##,
    ),
    Icon::new(
        "intro-plain",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M8 1h10v3.500l3 3.500H5l3-3.500zM1 21.500h24V25H1z"></path><path fill="currentColor" d="M7.500 9.500h11L23 20H3z"></path></svg>"##,
    ),
]);
pub const KEYS: Symbol = Symbol([
    Icon::new(
        "keys-plum",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M9 2h8v7H9zM1 11h7.500v8H1zM17.500 11H25v8h-7.500z"></path><path fill="#ffc71f" d="M9.700 11h6.600v8H9.700z"></path></svg>"##,
    ),
    Icon::new(
        "keys-yellow",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M9 2h8v7H9zM1 11h7.500v8H1zM17.500 11H25v8h-7.500z"></path><path fill="#fbf0dc" d="M9.700 11h6.600v8H9.700z"></path></svg>"##,
    ),
    Icon::new(
        "keys-paper",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M9 2h8v7H9zM1 11h7.500v8H1zM17.500 11H25v8h-7.500z"></path><path fill="#e39a00" d="M9.700 11h6.600v8H9.700z"></path></svg>"##,
    ),
    Icon::new(
        "keys-plain",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M9 2h8v7H9zM1 11h7.500v8H1zM17.500 11H25v8h-7.500z"></path><path fill="currentColor" d="M9.700 11h6.600v8H9.700z"></path></svg>"##,
    ),
]);
pub const LEAVE: Symbol = Symbol([
    Icon::new(
        "leave-plum",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M2 2h12v22H2z"></path><path fill="#ffc71f" d="M15.500 11h4V6l6.500 7-6.500 7v-5h-4z"></path></svg>"##,
    ),
    Icon::new(
        "leave-yellow",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M2 2h12v22H2z"></path><path fill="#fbf0dc" d="M15.500 11h4V6l6.500 7-6.500 7v-5h-4z"></path></svg>"##,
    ),
    Icon::new(
        "leave-paper",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M2 2h12v22H2z"></path><path fill="#e39a00" d="M15.500 11h4V6l6.500 7-6.500 7v-5h-4z"></path></svg>"##,
    ),
    Icon::new(
        "leave-plain",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M2 2h12v22H2z"></path><path fill="currentColor" d="M15.500 11h4V6l6.500 7-6.500 7v-5h-4z"></path></svg>"##,
    ),
]);
pub const LINK: Symbol = Symbol([
    Icon::new(
        "link-plum",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M11.500 17 8 20.500a2.500 2.500 0 0 1-3.500-3.500l5-5a2.500 2.500 0 0 1 3.300-.2l2.500-2.500a6 6 0 0 0-8.300.2l-5 5a6 6 0 1 0 8.500 8.500l3.500-3.500a7 7 0 0 1-2.500-2.500z"></path><path fill="#ffc71f" d="M14.500 9 18 5.500A2.500 2.500 0 0 1 21.500 9l-5 5a2.500 2.500 0 0 1-3.300.2l-2.500 2.500a6 6 0 0 0 8.300-.2l5-5A6 6 0 1 0 15.500 3L12 6.500A7 7 0 0 1 14.500 9z"></path></svg>"##,
    ),
    Icon::new(
        "link-yellow",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M11.500 17 8 20.500a2.500 2.500 0 0 1-3.500-3.500l5-5a2.500 2.500 0 0 1 3.300-.2l2.500-2.500a6 6 0 0 0-8.300.2l-5 5a6 6 0 1 0 8.500 8.500l3.500-3.500a7 7 0 0 1-2.500-2.500z"></path><path fill="#fbf0dc" d="M14.500 9 18 5.500A2.500 2.500 0 0 1 21.500 9l-5 5a2.500 2.500 0 0 1-3.300.2l-2.500 2.500a6 6 0 0 0 8.300-.2l5-5A6 6 0 1 0 15.500 3L12 6.500A7 7 0 0 1 14.500 9z"></path></svg>"##,
    ),
    Icon::new(
        "link-paper",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M11.500 17 8 20.500a2.500 2.500 0 0 1-3.500-3.500l5-5a2.500 2.500 0 0 1 3.300-.2l2.500-2.500a6 6 0 0 0-8.300.2l-5 5a6 6 0 1 0 8.500 8.500l3.500-3.500a7 7 0 0 1-2.500-2.500z"></path><path fill="#e39a00" d="M14.500 9 18 5.500A2.500 2.500 0 0 1 21.500 9l-5 5a2.500 2.500 0 0 1-3.300.2l-2.500 2.500a6 6 0 0 0 8.300-.2l5-5A6 6 0 1 0 15.500 3L12 6.500A7 7 0 0 1 14.500 9z"></path></svg>"##,
    ),
    Icon::new(
        "link-plain",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M11.500 17 8 20.500a2.500 2.500 0 0 1-3.500-3.500l5-5a2.500 2.500 0 0 1 3.300-.2l2.500-2.500a6 6 0 0 0-8.300.2l-5 5a6 6 0 1 0 8.500 8.500l3.500-3.500a7 7 0 0 1-2.500-2.500z"></path><path fill="currentColor" d="M14.500 9 18 5.500A2.500 2.500 0 0 1 21.500 9l-5 5a2.500 2.500 0 0 1-3.300.2l-2.500 2.500a6 6 0 0 0 8.300-.2l5-5A6 6 0 1 0 15.500 3L12 6.500A7 7 0 0 1 14.500 9z"></path></svg>"##,
    ),
]);
pub const LOCK: Symbol = Symbol([
    Icon::new(
        "lock-plum",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill-rule="evenodd" d="M7 11V8a6 6 0 0 1 12 0v3h-3.500V8a2.500 2.500 0 0 0-5 0v3z"></path><path fill="#ffc71f" d="M4 11.500h18V24H4z"></path></svg>"##,
    ),
    Icon::new(
        "lock-yellow",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill-rule="evenodd" d="M7 11V8a6 6 0 0 1 12 0v3h-3.500V8a2.500 2.500 0 0 0-5 0v3z"></path><path fill="#fbf0dc" d="M4 11.500h18V24H4z"></path></svg>"##,
    ),
    Icon::new(
        "lock-paper",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill-rule="evenodd" d="M7 11V8a6 6 0 0 1 12 0v3h-3.500V8a2.500 2.500 0 0 0-5 0v3z"></path><path fill="#e39a00" d="M4 11.500h18V24H4z"></path></svg>"##,
    ),
    Icon::new(
        "lock-plain",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill-rule="evenodd" d="M7 11V8a6 6 0 0 1 12 0v3h-3.500V8a2.500 2.500 0 0 0-5 0v3z"></path><path fill="currentColor" d="M4 11.500h18V24H4z"></path></svg>"##,
    ),
]);
pub const LOCKER: Symbol = Symbol([
    Icon::new(
        "locker-plum",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M3 2h9.300v20H3zM13.700 2H23v20h-9.300zM4 23h4v2H4zM18 23h4v2h-4z"></path><path fill="#ffc71f" d="M5.200 5h5v2.200h-5zM5.200 9h5v2.200h-5zM15.300 11h2.600v5h-2.600z"></path></svg>"##,
    ),
    Icon::new(
        "locker-yellow",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M3 2h9.300v20H3zM13.700 2H23v20h-9.300zM4 23h4v2H4zM18 23h4v2h-4z"></path><path fill="#fbf0dc" d="M5.200 5h5v2.200h-5zM5.200 9h5v2.200h-5zM15.300 11h2.600v5h-2.600z"></path></svg>"##,
    ),
    Icon::new(
        "locker-paper",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M3 2h9.300v20H3zM13.700 2H23v20h-9.300zM4 23h4v2H4zM18 23h4v2h-4z"></path><path fill="#e39a00" d="M5.200 5h5v2.200h-5zM5.200 9h5v2.200h-5zM15.300 11h2.600v5h-2.600z"></path></svg>"##,
    ),
    Icon::new(
        "locker-plain",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M3 2h9.300v20H3zM13.700 2H23v20h-9.300zM4 23h4v2H4zM18 23h4v2h-4z"></path><path fill="currentColor" d="M5.200 5h5v2.200h-5zM5.200 9h5v2.200h-5zM15.300 11h2.600v5h-2.600z"></path></svg>"##,
    ),
]);
pub const MAIL: Symbol = Symbol([
    Icon::new(
        "mail-plum",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M1.500 9.500 13 17.500l11.500-8V22h-23z"></path><path fill="#ffc71f" d="M1.500 4h23v2.500L13 14.500 1.500 6.500z"></path></svg>"##,
    ),
    Icon::new(
        "mail-yellow",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M1.500 9.500 13 17.500l11.500-8V22h-23z"></path><path fill="#fbf0dc" d="M1.500 4h23v2.500L13 14.500 1.500 6.500z"></path></svg>"##,
    ),
    Icon::new(
        "mail-paper",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M1.500 9.500 13 17.500l11.500-8V22h-23z"></path><path fill="#e39a00" d="M1.500 4h23v2.500L13 14.500 1.500 6.500z"></path></svg>"##,
    ),
    Icon::new(
        "mail-plain",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M1.500 9.500 13 17.500l11.500-8V22h-23z"></path><path fill="currentColor" d="M1.500 4h23v2.500L13 14.500 1.500 6.500z"></path></svg>"##,
    ),
]);
pub const MINUS: Symbol = Symbol([
    Icon::new(
        "minus-plum",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M3 10.500h20v5H3z"></path></svg>"##,
    ),
    Icon::new(
        "minus-yellow",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M3 10.500h20v5H3z"></path></svg>"##,
    ),
    Icon::new(
        "minus-paper",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M3 10.500h20v5H3z"></path></svg>"##,
    ),
    Icon::new(
        "minus-plain",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M3 10.500h20v5H3z"></path></svg>"##,
    ),
]);
pub const MOUSE: Symbol = Symbol([
    Icon::new(
        "mouse-plum",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M4 11h18v8c0 4-4 6-9 6s-9-2-9-6z"></path><path d="M4 9.500C4 4 7 1 12 1v8.500z"></path><path fill="#ffc71f" d="M14 1c5 0 8 3 8 8.500h-8z"></path></svg>"##,
    ),
    Icon::new(
        "mouse-yellow",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M4 11h18v8c0 4-4 6-9 6s-9-2-9-6z"></path><path d="M4 9.500C4 4 7 1 12 1v8.500z"></path><path fill="#fbf0dc" d="M14 1c5 0 8 3 8 8.500h-8z"></path></svg>"##,
    ),
    Icon::new(
        "mouse-paper",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M4 11h18v8c0 4-4 6-9 6s-9-2-9-6z"></path><path d="M4 9.500C4 4 7 1 12 1v8.500z"></path><path fill="#e39a00" d="M14 1c5 0 8 3 8 8.500h-8z"></path></svg>"##,
    ),
    Icon::new(
        "mouse-plain",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M4 11h18v8c0 4-4 6-9 6s-9-2-9-6z"></path><path d="M4 9.500C4 4 7 1 12 1v8.500z"></path><path fill="currentColor" d="M14 1c5 0 8 3 8 8.500h-8z"></path></svg>"##,
    ),
]);
pub const NAME: Symbol = Symbol([
    Icon::new(
        "name-plum",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill-rule="evenodd" d="M9.800 2h6.400L23 19h-5.200l-1.200-3.200H9.400L8.200 19H3zm1.200 9.700h4L13 6.400z"></path><path fill="#ffc71f" d="M3 21.500h20V25H3z"></path></svg>"##,
    ),
    Icon::new(
        "name-yellow",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill-rule="evenodd" d="M9.800 2h6.400L23 19h-5.200l-1.200-3.200H9.400L8.200 19H3zm1.200 9.700h4L13 6.400z"></path><path fill="#fbf0dc" d="M3 21.500h20V25H3z"></path></svg>"##,
    ),
    Icon::new(
        "name-paper",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill-rule="evenodd" d="M9.800 2h6.400L23 19h-5.200l-1.200-3.200H9.400L8.200 19H3zm1.200 9.700h4L13 6.400z"></path><path fill="#e39a00" d="M3 21.500h20V25H3z"></path></svg>"##,
    ),
    Icon::new(
        "name-plain",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill-rule="evenodd" d="M9.800 2h6.400L23 19h-5.200l-1.200-3.200H9.400L8.200 19H3zm1.200 9.700h4L13 6.400z"></path><path fill="currentColor" d="M3 21.500h20V25H3z"></path></svg>"##,
    ),
]);
pub const NEWS: Symbol = Symbol([
    Icon::new(
        "news-plum",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M3 3h20v20H3z"></path><path fill="#ffc71f" d="M7 7h12v5H7z"></path></svg>"##,
    ),
    Icon::new(
        "news-yellow",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M3 3h20v20H3z"></path><path fill="#fbf0dc" d="M7 7h12v5H7z"></path></svg>"##,
    ),
    Icon::new(
        "news-paper",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M3 3h20v20H3z"></path><path fill="#e39a00" d="M7 7h12v5H7z"></path></svg>"##,
    ),
    Icon::new(
        "news-plain",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M3 3h20v20H3z"></path><path fill="currentColor" d="M7 7h12v5H7z"></path></svg>"##,
    ),
]);
pub const NEXT: Symbol = Symbol([
    Icon::new(
        "next-plum",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill="#ffc71f" d="M9 3v20l11-10z"></path></svg>"##,
    ),
    Icon::new(
        "next-yellow",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill="#fbf0dc" d="M9 3v20l11-10z"></path></svg>"##,
    ),
    Icon::new(
        "next-paper",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill="#e39a00" d="M9 3v20l11-10z"></path></svg>"##,
    ),
    Icon::new(
        "next-plain",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill="currentColor" d="M9 3v20l11-10z"></path></svg>"##,
    ),
]);
pub const PAD: Symbol = Symbol([
    Icon::new(
        "pad-plum",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill-rule="evenodd" d="M7 5h12c3 0 4.500 1.500 5 4.500l1.500 9.500c.5 3.500-3.500 5-5.500 2.300L17 17.500H9l-3 3.800C4 24 0 22.500.5 19L2 9.500C2.500 6.500 4 5 7 5zm1 3v2H6v2.500h2v2h2.500v-2h2V10h-2V8z"></path><path fill="#ffc71f" d="M16 9.500h4.500v4.500H16z"></path></svg>"##,
    ),
    Icon::new(
        "pad-yellow",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill-rule="evenodd" d="M7 5h12c3 0 4.500 1.500 5 4.500l1.500 9.500c.5 3.500-3.500 5-5.500 2.300L17 17.500H9l-3 3.800C4 24 0 22.500.5 19L2 9.500C2.500 6.500 4 5 7 5zm1 3v2H6v2.500h2v2h2.500v-2h2V10h-2V8z"></path><path fill="#fbf0dc" d="M16 9.500h4.500v4.500H16z"></path></svg>"##,
    ),
    Icon::new(
        "pad-paper",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill-rule="evenodd" d="M7 5h12c3 0 4.500 1.500 5 4.500l1.500 9.500c.5 3.500-3.500 5-5.500 2.300L17 17.500H9l-3 3.800C4 24 0 22.500.5 19L2 9.500C2.500 6.500 4 5 7 5zm1 3v2H6v2.500h2v2h2.500v-2h2V10h-2V8z"></path><path fill="#e39a00" d="M16 9.500h4.500v4.500H16z"></path></svg>"##,
    ),
    Icon::new(
        "pad-plain",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill-rule="evenodd" d="M7 5h12c3 0 4.500 1.500 5 4.500l1.500 9.500c.5 3.500-3.500 5-5.500 2.300L17 17.500H9l-3 3.800C4 24 0 22.500.5 19L2 9.500C2.500 6.500 4 5 7 5zm1 3v2H6v2.500h2v2h2.500v-2h2V10h-2V8z"></path><path fill="currentColor" d="M16 9.500h4.500v4.500H16z"></path></svg>"##,
    ),
]);
pub const PARTING: Symbol = Symbol([
    Icon::new(
        "parting-plum",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill-rule="evenodd" d="M1 3h24v20H1zM4 6v14h18V6z"></path><path fill="#ffc71f" d="M14.500 7l-1 4.500 6-1.500-4 3.500 4.500 3-5.500-.5-1 4-2.500-3.500L6.500 18l2.500-4-3-3 4.500.5z"></path></svg>"##,
    ),
    Icon::new(
        "parting-yellow",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill-rule="evenodd" d="M1 3h24v20H1zM4 6v14h18V6z"></path><path fill="#fbf0dc" d="M14.500 7l-1 4.500 6-1.500-4 3.500 4.500 3-5.500-.5-1 4-2.500-3.500L6.500 18l2.500-4-3-3 4.500.5z"></path></svg>"##,
    ),
    Icon::new(
        "parting-paper",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill-rule="evenodd" d="M1 3h24v20H1zM4 6v14h18V6z"></path><path fill="#e39a00" d="M14.500 7l-1 4.500 6-1.500-4 3.500 4.500 3-5.500-.5-1 4-2.500-3.500L6.500 18l2.500-4-3-3 4.500.5z"></path></svg>"##,
    ),
    Icon::new(
        "parting-plain",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill-rule="evenodd" d="M1 3h24v20H1zM4 6v14h18V6z"></path><path fill="currentColor" d="M14.500 7l-1 4.500 6-1.500-4 3.500 4.500 3-5.500-.5-1 4-2.500-3.500L6.500 18l2.500-4-3-3 4.500.5z"></path></svg>"##,
    ),
]);
pub const PASTE: Symbol = Symbol([
    Icon::new(
        "paste-plum",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill-rule="evenodd" d="M3 4h20v21H3zm3.500 5v12.500h13V9z"></path><path fill="#ffc71f" d="M8.500 1h9v6h-9zM9 12h8v2.500H9zM9 16.500h8V19H9z"></path></svg>"##,
    ),
    Icon::new(
        "paste-yellow",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill-rule="evenodd" d="M3 4h20v21H3zm3.500 5v12.500h13V9z"></path><path fill="#fbf0dc" d="M8.500 1h9v6h-9zM9 12h8v2.500H9zM9 16.500h8V19H9z"></path></svg>"##,
    ),
    Icon::new(
        "paste-paper",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill-rule="evenodd" d="M3 4h20v21H3zm3.500 5v12.500h13V9z"></path><path fill="#e39a00" d="M8.500 1h9v6h-9zM9 12h8v2.500H9zM9 16.500h8V19H9z"></path></svg>"##,
    ),
    Icon::new(
        "paste-plain",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill-rule="evenodd" d="M3 4h20v21H3zm3.500 5v12.500h13V9z"></path><path fill="currentColor" d="M8.500 1h9v6h-9zM9 12h8v2.500H9zM9 16.500h8V19H9z"></path></svg>"##,
    ),
]);
pub const PAUSE: Symbol = Symbol([
    Icon::new(
        "pause-plum",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M4 2h7v22H4z"></path><path fill="#ffc71f" d="M15 2h7v22h-7z"></path></svg>"##,
    ),
    Icon::new(
        "pause-yellow",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M4 2h7v22H4z"></path><path fill="#fbf0dc" d="M15 2h7v22h-7z"></path></svg>"##,
    ),
    Icon::new(
        "pause-paper",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M4 2h7v22H4z"></path><path fill="#e39a00" d="M15 2h7v22h-7z"></path></svg>"##,
    ),
    Icon::new(
        "pause-plain",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M4 2h7v22H4z"></path><path fill="currentColor" d="M15 2h7v22h-7z"></path></svg>"##,
    ),
]);
pub const PENCIL: Symbol = Symbol([
    Icon::new(
        "pencil-plum",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M3 23l1.500-6.500L17 4l5 5L9.500 21.500z"></path><path fill="#ffc71f" d="M18.300 2.700 20.500.5l5 5-2.200 2.200z"></path></svg>"##,
    ),
    Icon::new(
        "pencil-yellow",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M3 23l1.500-6.500L17 4l5 5L9.500 21.500z"></path><path fill="#fbf0dc" d="M18.300 2.700 20.500.5l5 5-2.200 2.200z"></path></svg>"##,
    ),
    Icon::new(
        "pencil-paper",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M3 23l1.500-6.500L17 4l5 5L9.500 21.500z"></path><path fill="#e39a00" d="M18.300 2.700 20.500.5l5 5-2.200 2.200z"></path></svg>"##,
    ),
    Icon::new(
        "pencil-plain",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M3 23l1.500-6.500L17 4l5 5L9.500 21.500z"></path><path fill="currentColor" d="M18.300 2.700 20.500.5l5 5-2.200 2.200z"></path></svg>"##,
    ),
]);
pub const PEOPLE: Symbol = Symbol([
    Icon::new(
        "people-plum",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><g transform="translate(-2 7.5) scale(0.72)"><path d="M5.500 9.500C5.500 4 8.500 1 13 1s7.500 3 7.500 8.500V15c0 1.700-1 2.700-2.700 2.700H8.200c-1.700 0-2.700-1-2.700-2.700zM2.500 8h2.200v6.500H2.500zM21.300 8h2.200v6.500h-2.200z"></path><path fill="#ffc71f" d="M6.800 8h12.400v4.600H6.800z"></path><path d="M2 25c.3-3.600 2.700-5.500 6-5.500h10c3.300 0 5.700 1.900 6 5.500z"></path></g><g transform="translate(11 0) scale(0.62)"><path d="M5.500 9.500C5.500 4 8.500 1 13 1s7.500 3 7.500 8.500V15c0 1.700-1 2.700-2.700 2.700H8.200c-1.700 0-2.700-1-2.700-2.700zM2.500 8h2.200v6.500H2.500zM21.300 8h2.200v6.500h-2.200z"></path><path fill="#ffc71f" d="M6.800 8h12.400v4.600H6.800z"></path><path d="M2 25c.3-3.600 2.700-5.500 6-5.500h10c3.300 0 5.700 1.900 6 5.500z"></path></g></svg>"##,
    ),
    Icon::new(
        "people-yellow",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><g transform="translate(-2 7.5) scale(0.72)"><path d="M5.500 9.500C5.500 4 8.500 1 13 1s7.500 3 7.500 8.500V15c0 1.700-1 2.700-2.700 2.700H8.200c-1.700 0-2.700-1-2.700-2.700zM2.500 8h2.200v6.500H2.500zM21.300 8h2.200v6.500h-2.200z"></path><path fill="#fbf0dc" d="M6.800 8h12.400v4.600H6.800z"></path><path d="M2 25c.3-3.600 2.700-5.500 6-5.500h10c3.300 0 5.700 1.900 6 5.500z"></path></g><g transform="translate(11 0) scale(0.62)"><path d="M5.500 9.500C5.500 4 8.500 1 13 1s7.500 3 7.500 8.500V15c0 1.700-1 2.700-2.700 2.700H8.200c-1.700 0-2.700-1-2.700-2.700zM2.500 8h2.200v6.500H2.500zM21.300 8h2.200v6.500h-2.200z"></path><path fill="#fbf0dc" d="M6.800 8h12.400v4.600H6.800z"></path><path d="M2 25c.3-3.600 2.700-5.500 6-5.500h10c3.300 0 5.700 1.900 6 5.500z"></path></g></svg>"##,
    ),
    Icon::new(
        "people-paper",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><g transform="translate(-2 7.5) scale(0.72)"><path d="M5.500 9.500C5.500 4 8.500 1 13 1s7.500 3 7.500 8.500V15c0 1.700-1 2.700-2.700 2.700H8.200c-1.700 0-2.700-1-2.700-2.700zM2.500 8h2.200v6.500H2.500zM21.300 8h2.200v6.500h-2.200z"></path><path fill="#e39a00" d="M6.800 8h12.400v4.600H6.800z"></path><path d="M2 25c.3-3.600 2.700-5.500 6-5.500h10c3.300 0 5.700 1.900 6 5.500z"></path></g><g transform="translate(11 0) scale(0.62)"><path d="M5.500 9.500C5.500 4 8.500 1 13 1s7.500 3 7.500 8.500V15c0 1.700-1 2.700-2.700 2.700H8.200c-1.700 0-2.700-1-2.700-2.700zM2.500 8h2.200v6.500H2.500zM21.300 8h2.200v6.500h-2.200z"></path><path fill="#e39a00" d="M6.800 8h12.400v4.600H6.800z"></path><path d="M2 25c.3-3.600 2.700-5.500 6-5.500h10c3.300 0 5.700 1.900 6 5.500z"></path></g></svg>"##,
    ),
    Icon::new(
        "people-plain",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><g transform="translate(-2 7.5) scale(0.72)"><path d="M5.500 9.500C5.500 4 8.500 1 13 1s7.500 3 7.500 8.500V15c0 1.700-1 2.700-2.700 2.700H8.200c-1.700 0-2.700-1-2.700-2.700zM2.500 8h2.200v6.500H2.500zM21.300 8h2.200v6.500h-2.200z"></path><path fill="currentColor" d="M6.800 8h12.400v4.600H6.800z"></path><path d="M2 25c.3-3.600 2.700-5.500 6-5.500h10c3.300 0 5.700 1.900 6 5.500z"></path></g><g transform="translate(11 0) scale(0.62)"><path d="M5.500 9.500C5.500 4 8.500 1 13 1s7.500 3 7.500 8.500V15c0 1.700-1 2.700-2.700 2.700H8.200c-1.700 0-2.700-1-2.700-2.700zM2.500 8h2.200v6.500H2.500zM21.300 8h2.200v6.500h-2.200z"></path><path fill="currentColor" d="M6.800 8h12.400v4.600H6.800z"></path><path d="M2 25c.3-3.600 2.700-5.500 6-5.500h10c3.300 0 5.700 1.900 6 5.500z"></path></g></svg>"##,
    ),
]);
pub const PERSON: Symbol = Symbol([
    Icon::new(
        "person-plum",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M5.500 9.500C5.500 4 8.500 1 13 1s7.500 3 7.500 8.500V15c0 1.700-1 2.700-2.700 2.700H8.200c-1.700 0-2.700-1-2.700-2.700zM2.500 8h2.200v6.500H2.500zM21.300 8h2.200v6.500h-2.200z"></path><path fill="#ffc71f" d="M6.800 8h12.400v4.600H6.800z"></path><path d="M2 25c.3-3.600 2.700-5.500 6-5.500h10c3.300 0 5.700 1.900 6 5.500z"></path></svg>"##,
    ),
    Icon::new(
        "person-yellow",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M5.500 9.500C5.500 4 8.500 1 13 1s7.500 3 7.500 8.500V15c0 1.700-1 2.700-2.700 2.700H8.200c-1.700 0-2.700-1-2.700-2.700zM2.500 8h2.200v6.500H2.500zM21.300 8h2.200v6.500h-2.200z"></path><path fill="#fbf0dc" d="M6.800 8h12.400v4.600H6.800z"></path><path d="M2 25c.3-3.600 2.700-5.500 6-5.500h10c3.300 0 5.700 1.900 6 5.500z"></path></svg>"##,
    ),
    Icon::new(
        "person-paper",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M5.500 9.500C5.500 4 8.500 1 13 1s7.500 3 7.500 8.500V15c0 1.700-1 2.700-2.700 2.700H8.200c-1.700 0-2.700-1-2.700-2.700zM2.500 8h2.200v6.500H2.500zM21.300 8h2.200v6.500h-2.200z"></path><path fill="#e39a00" d="M6.800 8h12.400v4.600H6.800z"></path><path d="M2 25c.3-3.600 2.700-5.500 6-5.500h10c3.300 0 5.700 1.900 6 5.500z"></path></svg>"##,
    ),
    Icon::new(
        "person-plain",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M5.500 9.500C5.500 4 8.500 1 13 1s7.500 3 7.500 8.500V15c0 1.700-1 2.700-2.700 2.700H8.200c-1.700 0-2.700-1-2.700-2.700zM2.500 8h2.200v6.500H2.500zM21.300 8h2.200v6.500h-2.200z"></path><path fill="currentColor" d="M6.800 8h12.400v4.600H6.800z"></path><path d="M2 25c.3-3.600 2.700-5.500 6-5.500h10c3.300 0 5.700 1.900 6 5.500z"></path></svg>"##,
    ),
]);
pub const PHONE: Symbol = Symbol([
    Icon::new(
        "phone-plum",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill-rule="evenodd" d="M7 1h12v24H7zm2.500 3.500v14h7v-14z"></path><path fill="#ffc71f" d="M11.500 20.300h3v2.400h-3z"></path></svg>"##,
    ),
    Icon::new(
        "phone-yellow",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill-rule="evenodd" d="M7 1h12v24H7zm2.500 3.500v14h7v-14z"></path><path fill="#fbf0dc" d="M11.500 20.300h3v2.400h-3z"></path></svg>"##,
    ),
    Icon::new(
        "phone-paper",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill-rule="evenodd" d="M7 1h12v24H7zm2.500 3.500v14h7v-14z"></path><path fill="#e39a00" d="M11.500 20.300h3v2.400h-3z"></path></svg>"##,
    ),
    Icon::new(
        "phone-plain",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill-rule="evenodd" d="M7 1h12v24H7zm2.500 3.500v14h7v-14z"></path><path fill="currentColor" d="M11.500 20.300h3v2.400h-3z"></path></svg>"##,
    ),
]);
pub const PLAY: Symbol = Symbol([
    Icon::new("play-plum", r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M5 2v22l18-11z"></path></svg>"##),
    Icon::new(
        "play-yellow",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M5 2v22l18-11z"></path></svg>"##,
    ),
    Icon::new("play-paper", r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M5 2v22l18-11z"></path></svg>"##),
    Icon::new("play-plain", r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M5 2v22l18-11z"></path></svg>"##),
]);
pub const PLUS: Symbol = Symbol([
    Icon::new(
        "plus-plum",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill="#ffc71f" d="M10.500 3h5v7.500H23v5h-7.500V23h-5v-7.500H3v-5h7.500z"></path></svg>"##,
    ),
    Icon::new(
        "plus-yellow",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill="#fbf0dc" d="M10.500 3h5v7.500H23v5h-7.500V23h-5v-7.500H3v-5h7.500z"></path></svg>"##,
    ),
    Icon::new(
        "plus-paper",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill="#e39a00" d="M10.500 3h5v7.500H23v5h-7.500V23h-5v-7.500H3v-5h7.500z"></path></svg>"##,
    ),
    Icon::new(
        "plus-plain",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill="currentColor" d="M10.500 3h5v7.500H23v5h-7.500V23h-5v-7.500H3v-5h7.500z"></path></svg>"##,
    ),
]);
pub const RANKED: Symbol = Symbol([
    Icon::new(
        "ranked-plum",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M13 10.500 24 18v6.500L13 17 2 24.500V18z"></path><path fill="#ffc71f" d="M13 1.500 24 9v6.500L13 8 2 15.500V9z"></path></svg>"##,
    ),
    Icon::new(
        "ranked-yellow",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M13 10.500 24 18v6.500L13 17 2 24.500V18z"></path><path fill="#fbf0dc" d="M13 1.500 24 9v6.500L13 8 2 15.500V9z"></path></svg>"##,
    ),
    Icon::new(
        "ranked-paper",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M13 10.500 24 18v6.500L13 17 2 24.500V18z"></path><path fill="#e39a00" d="M13 1.500 24 9v6.500L13 8 2 15.500V9z"></path></svg>"##,
    ),
    Icon::new(
        "ranked-plain",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M13 10.500 24 18v6.500L13 17 2 24.500V18z"></path><path fill="currentColor" d="M13 1.500 24 9v6.500L13 8 2 15.500V9z"></path></svg>"##,
    ),
]);
pub const REDO: Symbol = Symbol([
    Icon::new(
        "redo-plum",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M13 3.500A9.500 9.500 0 1 0 22.500 13h-4A5.500 5.500 0 1 1 13 7.500z"></path><path fill="#ffc71f" d="M12.500 0 20 5.500l-7.500 5.500z"></path></svg>"##,
    ),
    Icon::new(
        "redo-yellow",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M13 3.500A9.500 9.500 0 1 0 22.500 13h-4A5.500 5.500 0 1 1 13 7.500z"></path><path fill="#fbf0dc" d="M12.500 0 20 5.500l-7.500 5.500z"></path></svg>"##,
    ),
    Icon::new(
        "redo-paper",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M13 3.500A9.500 9.500 0 1 0 22.500 13h-4A5.500 5.500 0 1 1 13 7.500z"></path><path fill="#e39a00" d="M12.500 0 20 5.500l-7.500 5.500z"></path></svg>"##,
    ),
    Icon::new(
        "redo-plain",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M13 3.500A9.500 9.500 0 1 0 22.500 13h-4A5.500 5.500 0 1 1 13 7.500z"></path><path fill="currentColor" d="M12.500 0 20 5.500l-7.500 5.500z"></path></svg>"##,
    ),
]);
pub const ROBOT: Symbol = Symbol([
    Icon::new(
        "robot-plum",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><g transform="translate(-2.6 1.6) scale(1.2)"><path d="M5.500 9.500C5.500 4 8.500 1 13 1s7.500 3 7.500 8.500V15c0 1.700-1 2.700-2.700 2.700H8.200c-1.700 0-2.700-1-2.700-2.700zM2.500 8h2.200v6.500H2.500zM21.300 8h2.200v6.500h-2.200z"></path><path fill="#ffc71f" d="M6.800 8h12.400v4.600H6.800z"></path></g></svg>"##,
    ),
    Icon::new(
        "robot-yellow",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><g transform="translate(-2.6 1.6) scale(1.2)"><path d="M5.500 9.500C5.500 4 8.500 1 13 1s7.500 3 7.500 8.500V15c0 1.700-1 2.700-2.700 2.700H8.200c-1.700 0-2.700-1-2.700-2.700zM2.500 8h2.200v6.500H2.500zM21.300 8h2.200v6.500h-2.200z"></path><path fill="#fbf0dc" d="M6.800 8h12.400v4.600H6.800z"></path></g></svg>"##,
    ),
    Icon::new(
        "robot-paper",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><g transform="translate(-2.6 1.6) scale(1.2)"><path d="M5.500 9.500C5.500 4 8.500 1 13 1s7.500 3 7.500 8.500V15c0 1.700-1 2.700-2.700 2.700H8.200c-1.700 0-2.700-1-2.700-2.700zM2.500 8h2.200v6.500H2.500zM21.300 8h2.200v6.500h-2.200z"></path><path fill="#e39a00" d="M6.800 8h12.400v4.600H6.800z"></path></g></svg>"##,
    ),
    Icon::new(
        "robot-plain",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><g transform="translate(-2.6 1.6) scale(1.2)"><path d="M5.500 9.500C5.500 4 8.500 1 13 1s7.500 3 7.500 8.500V15c0 1.700-1 2.700-2.700 2.700H8.200c-1.700 0-2.700-1-2.700-2.700zM2.500 8h2.200v6.500H2.500zM21.300 8h2.200v6.500h-2.200z"></path><path fill="currentColor" d="M6.800 8h12.400v4.600H6.800z"></path></g></svg>"##,
    ),
]);
pub const SCREEN: Symbol = Symbol([
    Icon::new(
        "screen-plum",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M1 3h24v15H1zM8 21h10v3.500H8z"></path><path fill="#ffc71f" d="M4.500 6.500h9v8h-9z"></path></svg>"##,
    ),
    Icon::new(
        "screen-yellow",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M1 3h24v15H1zM8 21h10v3.500H8z"></path><path fill="#fbf0dc" d="M4.500 6.500h9v8h-9z"></path></svg>"##,
    ),
    Icon::new(
        "screen-paper",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M1 3h24v15H1zM8 21h10v3.500H8z"></path><path fill="#e39a00" d="M4.500 6.500h9v8h-9z"></path></svg>"##,
    ),
    Icon::new(
        "screen-plain",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M1 3h24v15H1zM8 21h10v3.500H8z"></path><path fill="currentColor" d="M4.500 6.500h9v8h-9z"></path></svg>"##,
    ),
]);
pub const SEARCH: Symbol = Symbol([
    Icon::new(
        "search-plum",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill-rule="evenodd" d="M11 1.500a9.500 9.500 0 1 0 0 19 9.500 9.500 0 0 0 0-19zm0 4a5.500 5.500 0 1 1 0 11 5.500 5.500 0 0 1 0-11z"></path><path fill="#ffc71f" d="m17 20 3-3 5 5-3 3z"></path></svg>"##,
    ),
    Icon::new(
        "search-yellow",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill-rule="evenodd" d="M11 1.500a9.500 9.500 0 1 0 0 19 9.500 9.500 0 0 0 0-19zm0 4a5.500 5.500 0 1 1 0 11 5.500 5.500 0 0 1 0-11z"></path><path fill="#fbf0dc" d="m17 20 3-3 5 5-3 3z"></path></svg>"##,
    ),
    Icon::new(
        "search-paper",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill-rule="evenodd" d="M11 1.500a9.500 9.500 0 1 0 0 19 9.500 9.500 0 0 0 0-19zm0 4a5.500 5.500 0 1 1 0 11 5.500 5.500 0 0 1 0-11z"></path><path fill="#e39a00" d="m17 20 3-3 5 5-3 3z"></path></svg>"##,
    ),
    Icon::new(
        "search-plain",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill-rule="evenodd" d="M11 1.500a9.500 9.500 0 1 0 0 19 9.500 9.500 0 0 0 0-19zm0 4a5.500 5.500 0 1 1 0 11 5.500 5.500 0 0 1 0-11z"></path><path fill="currentColor" d="m17 20 3-3 5 5-3 3z"></path></svg>"##,
    ),
]);
pub const SETTINGS: Symbol = Symbol([
    Icon::new(
        "settings-plum",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M2 6h22v3H2zM2 17h22v3H2z"></path><path fill="#ffc71f" d="M6 3h5v9H6zM15 14h5v9h-5z"></path></svg>"##,
    ),
    Icon::new(
        "settings-yellow",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M2 6h22v3H2zM2 17h22v3H2z"></path><path fill="#fbf0dc" d="M6 3h5v9H6zM15 14h5v9h-5z"></path></svg>"##,
    ),
    Icon::new(
        "settings-paper",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M2 6h22v3H2zM2 17h22v3H2z"></path><path fill="#e39a00" d="M6 3h5v9H6zM15 14h5v9h-5z"></path></svg>"##,
    ),
    Icon::new(
        "settings-plain",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M2 6h22v3H2zM2 17h22v3H2z"></path><path fill="currentColor" d="M6 3h5v9H6zM15 14h5v9h-5z"></path></svg>"##,
    ),
]);
pub const SOUND: Symbol = Symbol([
    Icon::new(
        "sound-plum",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M1 8.500h5.500L14 2.500v21l-7.500-6H1z"></path><path fill="#ffc71f" d="M16.500 8H20v10h-3.500zM22 4.500h3.500v17H22z"></path></svg>"##,
    ),
    Icon::new(
        "sound-yellow",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M1 8.500h5.500L14 2.500v21l-7.500-6H1z"></path><path fill="#fbf0dc" d="M16.500 8H20v10h-3.500zM22 4.500h3.500v17H22z"></path></svg>"##,
    ),
    Icon::new(
        "sound-paper",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M1 8.500h5.500L14 2.500v21l-7.500-6H1z"></path><path fill="#e39a00" d="M16.500 8H20v10h-3.500zM22 4.500h3.500v17H22z"></path></svg>"##,
    ),
    Icon::new(
        "sound-plain",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M1 8.500h5.500L14 2.500v21l-7.500-6H1z"></path><path fill="currentColor" d="M16.500 8H20v10h-3.500zM22 4.500h3.500v17H22z"></path></svg>"##,
    ),
]);
pub const SPAWN: Symbol = Symbol([
    Icon::new(
        "spawn-plum",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M10.500 1h5v8H21l-8 8.500L5 9h5.500z"></path><path fill="#ffc71f" d="M1 20h24v4.500H1z"></path></svg>"##,
    ),
    Icon::new(
        "spawn-yellow",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M10.500 1h5v8H21l-8 8.500L5 9h5.500z"></path><path fill="#fbf0dc" d="M1 20h24v4.500H1z"></path></svg>"##,
    ),
    Icon::new(
        "spawn-paper",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M10.500 1h5v8H21l-8 8.500L5 9h5.500z"></path><path fill="#e39a00" d="M1 20h24v4.500H1z"></path></svg>"##,
    ),
    Icon::new(
        "spawn-plain",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M10.500 1h5v8H21l-8 8.500L5 9h5.500z"></path><path fill="currentColor" d="M1 20h24v4.500H1z"></path></svg>"##,
    ),
]);
pub const STALL: Symbol = Symbol([
    Icon::new(
        "stall-plum",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M2.500 14.500H6V25H2.500zM20 14.500h3.500V25H20zM7 17h12v8H7z"></path><path fill="#ffc71f" d="M4.500 1.500h17l4 8a3.100 3.100 0 0 1-6.200 0 3.150 3.150 0 0 1-6.300 0 3.150 3.150 0 0 1-6.300 0 3.100 3.100 0 0 1-6.200 0z"></path></svg>"##,
    ),
    Icon::new(
        "stall-yellow",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M2.500 14.500H6V25H2.500zM20 14.500h3.500V25H20zM7 17h12v8H7z"></path><path fill="#fbf0dc" d="M4.500 1.500h17l4 8a3.100 3.100 0 0 1-6.200 0 3.150 3.150 0 0 1-6.300 0 3.150 3.150 0 0 1-6.300 0 3.100 3.100 0 0 1-6.200 0z"></path></svg>"##,
    ),
    Icon::new(
        "stall-paper",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M2.500 14.500H6V25H2.500zM20 14.500h3.500V25H20zM7 17h12v8H7z"></path><path fill="#e39a00" d="M4.500 1.500h17l4 8a3.100 3.100 0 0 1-6.200 0 3.150 3.150 0 0 1-6.300 0 3.150 3.150 0 0 1-6.300 0 3.100 3.100 0 0 1-6.200 0z"></path></svg>"##,
    ),
    Icon::new(
        "stall-plain",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M2.500 14.500H6V25H2.500zM20 14.500h3.500V25H20zM7 17h12v8H7z"></path><path fill="currentColor" d="M4.500 1.500h17l4 8a3.100 3.100 0 0 1-6.200 0 3.150 3.150 0 0 1-6.300 0 3.150 3.150 0 0 1-6.300 0 3.100 3.100 0 0 1-6.200 0z"></path></svg>"##,
    ),
]);
pub const TAG: Symbol = Symbol([
    Icon::new(
        "tag-plum",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M1 2h13l11 11-11 12L1 13z"></path><circle fill="#ffc71f" cx="7.500" cy="8" r="2.800"></circle></svg>"##,
    ),
    Icon::new(
        "tag-yellow",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M1 2h13l11 11-11 12L1 13z"></path><circle fill="#fbf0dc" cx="7.500" cy="8" r="2.800"></circle></svg>"##,
    ),
    Icon::new(
        "tag-paper",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M1 2h13l11 11-11 12L1 13z"></path><circle fill="#e39a00" cx="7.500" cy="8" r="2.800"></circle></svg>"##,
    ),
    Icon::new(
        "tag-plain",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M1 2h13l11 11-11 12L1 13z"></path><circle fill="currentColor" cx="7.500" cy="8" r="2.800"></circle></svg>"##,
    ),
]);
pub const TARGET: Symbol = Symbol([
    Icon::new(
        "target-plum",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill-rule="evenodd" d="M13 1a12 12 0 1 0 0 24 12 12 0 0 0 0-24zm0 4.500a7.500 7.500 0 1 1 0 15 7.500 7.500 0 0 1 0-15z"></path><circle fill="#ffc71f" cx="13" cy="13" r="4"></circle></svg>"##,
    ),
    Icon::new(
        "target-yellow",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill-rule="evenodd" d="M13 1a12 12 0 1 0 0 24 12 12 0 0 0 0-24zm0 4.500a7.500 7.500 0 1 1 0 15 7.500 7.500 0 0 1 0-15z"></path><circle fill="#fbf0dc" cx="13" cy="13" r="4"></circle></svg>"##,
    ),
    Icon::new(
        "target-paper",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill-rule="evenodd" d="M13 1a12 12 0 1 0 0 24 12 12 0 0 0 0-24zm0 4.500a7.500 7.500 0 1 1 0 15 7.500 7.500 0 0 1 0-15z"></path><circle fill="#e39a00" cx="13" cy="13" r="4"></circle></svg>"##,
    ),
    Icon::new(
        "target-plain",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill-rule="evenodd" d="M13 1a12 12 0 1 0 0 24 12 12 0 0 0 0-24zm0 4.500a7.500 7.500 0 1 1 0 15 7.500 7.500 0 0 1 0-15z"></path><circle fill="currentColor" cx="13" cy="13" r="4"></circle></svg>"##,
    ),
]);
pub const TAUNT: Symbol = Symbol([
    Icon::new(
        "taunt-plum",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M8 12.500V4.200a1.600 1.600 0 0 1 3.200 0V11h.8V2.600a1.600 1.600 0 0 1 3.200 0V11h.8V4a1.600 1.600 0 0 1 3.200 0v8h.8V7a1.500 1.500 0 0 1 3 0v8.500L21 20H9l-6-7.200c-1-1.600 1.200-3 2.500-1.900z"></path><path fill="#ffc71f" d="M9 21.500h12V25H9z"></path></svg>"##,
    ),
    Icon::new(
        "taunt-yellow",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M8 12.500V4.200a1.600 1.600 0 0 1 3.200 0V11h.8V2.600a1.600 1.600 0 0 1 3.200 0V11h.8V4a1.600 1.600 0 0 1 3.200 0v8h.8V7a1.500 1.500 0 0 1 3 0v8.500L21 20H9l-6-7.200c-1-1.600 1.200-3 2.500-1.900z"></path><path fill="#fbf0dc" d="M9 21.500h12V25H9z"></path></svg>"##,
    ),
    Icon::new(
        "taunt-paper",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M8 12.500V4.200a1.600 1.600 0 0 1 3.200 0V11h.8V2.600a1.600 1.600 0 0 1 3.200 0V11h.8V4a1.600 1.600 0 0 1 3.200 0v8h.8V7a1.500 1.500 0 0 1 3 0v8.500L21 20H9l-6-7.200c-1-1.600 1.200-3 2.500-1.900z"></path><path fill="#e39a00" d="M9 21.500h12V25H9z"></path></svg>"##,
    ),
    Icon::new(
        "taunt-plain",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M8 12.500V4.200a1.600 1.600 0 0 1 3.200 0V11h.8V2.600a1.600 1.600 0 0 1 3.200 0V11h.8V4a1.600 1.600 0 0 1 3.200 0v8h.8V7a1.500 1.500 0 0 1 3 0v8.500L21 20H9l-6-7.200c-1-1.600 1.200-3 2.500-1.900z"></path><path fill="currentColor" d="M9 21.500h12V25H9z"></path></svg>"##,
    ),
]);
pub const TEAMS: Symbol = Symbol([
    Icon::new(
        "teams-plum",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M1 3h3.200v21H1zM5.200 3h7l-2 4 2 4h-7z"></path><path fill="#ffc71f" d="M14 3h3.200v21H14zM18.200 3H25.500l-2 4 2 4h-7.300z"></path></svg>"##,
    ),
    Icon::new(
        "teams-yellow",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M1 3h3.200v21H1zM5.200 3h7l-2 4 2 4h-7z"></path><path fill="#fbf0dc" d="M14 3h3.200v21H14zM18.200 3H25.500l-2 4 2 4h-7.300z"></path></svg>"##,
    ),
    Icon::new(
        "teams-paper",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M1 3h3.200v21H1zM5.200 3h7l-2 4 2 4h-7z"></path><path fill="#e39a00" d="M14 3h3.200v21H14zM18.200 3H25.500l-2 4 2 4h-7.300z"></path></svg>"##,
    ),
    Icon::new(
        "teams-plain",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M1 3h3.200v21H1zM5.200 3h7l-2 4 2 4h-7z"></path><path fill="currentColor" d="M14 3h3.200v21H14zM18.200 3H25.500l-2 4 2 4h-7.300z"></path></svg>"##,
    ),
]);
pub const TRADES: Symbol = Symbol([
    Icon::new(
        "trades-plum",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M2 6h13V2l9 6.500L15 15v-4H2z"></path><path fill="#ffc71f" d="M24 15H11v-3.500L2 18l9 6.500V20h13z"></path></svg>"##,
    ),
    Icon::new(
        "trades-yellow",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M2 6h13V2l9 6.500L15 15v-4H2z"></path><path fill="#fbf0dc" d="M24 15H11v-3.500L2 18l9 6.500V20h13z"></path></svg>"##,
    ),
    Icon::new(
        "trades-paper",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M2 6h13V2l9 6.500L15 15v-4H2z"></path><path fill="#e39a00" d="M24 15H11v-3.500L2 18l9 6.500V20h13z"></path></svg>"##,
    ),
    Icon::new(
        "trades-plain",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M2 6h13V2l9 6.500L15 15v-4H2z"></path><path fill="currentColor" d="M24 15H11v-3.500L2 18l9 6.500V20h13z"></path></svg>"##,
    ),
]);
pub const UNDO: Symbol = Symbol([
    Icon::new(
        "undo-plum",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M13 4a9 9 0 1 1-8.600 11.700l3.400-1A5.500 5.500 0 1 0 13 7.500V11L5.500 5.700 13 .5z"></path></svg>"##,
    ),
    Icon::new(
        "undo-yellow",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M13 4a9 9 0 1 1-8.600 11.700l3.400-1A5.500 5.500 0 1 0 13 7.500V11L5.500 5.700 13 .5z"></path></svg>"##,
    ),
    Icon::new(
        "undo-paper",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M13 4a9 9 0 1 1-8.600 11.700l3.400-1A5.500 5.500 0 1 0 13 7.500V11L5.500 5.700 13 .5z"></path></svg>"##,
    ),
    Icon::new(
        "undo-plain",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M13 4a9 9 0 1 1-8.600 11.700l3.400-1A5.500 5.500 0 1 0 13 7.500V11L5.500 5.700 13 .5z"></path></svg>"##,
    ),
]);
pub const VAULT: Symbol = Symbol([
    Icon::new(
        "vault-plum",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill-rule="evenodd" d="M1 1h24v22H1zM13 4a8 8 0 1 0 0 16 8 8 0 0 0 0-16zM3 23h5v2H3zM18 23h5v2h-5z"></path><path fill="#ffc71f" d="M11.700 5.500h2.600v3.900l3.400-2 1.300 2.300-3.400 2 3.400 2-1.300 2.300-3.400-2v3.900h-2.600v-3.900l-3.400 2L7 13.700l3.400-2-3.400-2 1.300-2.300 3.400 2z"></path></svg>"##,
    ),
    Icon::new(
        "vault-yellow",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill-rule="evenodd" d="M1 1h24v22H1zM13 4a8 8 0 1 0 0 16 8 8 0 0 0 0-16zM3 23h5v2H3zM18 23h5v2h-5z"></path><path fill="#fbf0dc" d="M11.700 5.500h2.600v3.900l3.400-2 1.300 2.300-3.400 2 3.400 2-1.300 2.300-3.400-2v3.900h-2.600v-3.900l-3.400 2L7 13.700l3.400-2-3.400-2 1.300-2.300 3.400 2z"></path></svg>"##,
    ),
    Icon::new(
        "vault-paper",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill-rule="evenodd" d="M1 1h24v22H1zM13 4a8 8 0 1 0 0 16 8 8 0 0 0 0-16zM3 23h5v2H3zM18 23h5v2h-5z"></path><path fill="#e39a00" d="M11.700 5.500h2.600v3.900l3.400-2 1.300 2.300-3.400 2 3.400 2-1.300 2.300-3.400-2v3.900h-2.600v-3.900l-3.400 2L7 13.700l3.400-2-3.400-2 1.300-2.300 3.400 2z"></path></svg>"##,
    ),
    Icon::new(
        "vault-plain",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill-rule="evenodd" d="M1 1h24v22H1zM13 4a8 8 0 1 0 0 16 8 8 0 0 0 0-16zM3 23h5v2H3zM18 23h5v2h-5z"></path><path fill="currentColor" d="M11.700 5.500h2.600v3.900l3.400-2 1.300 2.300-3.400 2 3.400 2-1.300 2.300-3.400-2v3.900h-2.600v-3.900l-3.400 2L7 13.700l3.400-2-3.400-2 1.300-2.300 3.400 2z"></path></svg>"##,
    ),
]);
pub const WATCH: Symbol = Symbol([
    Icon::new(
        "watch-plum",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M13 5a10 10 0 1 0 0 20 10 10 0 0 0 0-20z"></path><path fill="#ffc71f" d="M10 1h6v3h-6zM11.500 9h3v5l4 2.600-1.600 2.500-5.400-3.500z"></path></svg>"##,
    ),
    Icon::new(
        "watch-yellow",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M13 5a10 10 0 1 0 0 20 10 10 0 0 0 0-20z"></path><path fill="#fbf0dc" d="M10 1h6v3h-6zM11.500 9h3v5l4 2.600-1.600 2.500-5.400-3.500z"></path></svg>"##,
    ),
    Icon::new(
        "watch-paper",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M13 5a10 10 0 1 0 0 20 10 10 0 0 0 0-20z"></path><path fill="#e39a00" d="M10 1h6v3h-6zM11.500 9h3v5l4 2.600-1.600 2.500-5.400-3.500z"></path></svg>"##,
    ),
    Icon::new(
        "watch-plain",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M13 5a10 10 0 1 0 0 20 10 10 0 0 0 0-20z"></path><path fill="currentColor" d="M10 1h6v3h-6zM11.500 9h3v5l4 2.600-1.600 2.500-5.400-3.500z"></path></svg>"##,
    ),
]);
pub const WINGS: Symbol = Symbol([
    Icon::new(
        "wings-plum",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M11 9 1 2v8l4 1.500L2.500 13l5 3-2 2 5.500 2zM15 9l10-7v8l-4 1.500 2.500 1.500-5 3 2 2-5.500 2z"></path><path fill="#ffc71f" d="M11.800 6h2.400v18h-2.400z"></path></svg>"##,
    ),
    Icon::new(
        "wings-yellow",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M11 9 1 2v8l4 1.500L2.500 13l5 3-2 2 5.500 2zM15 9l10-7v8l-4 1.500 2.500 1.500-5 3 2 2-5.500 2z"></path><path fill="#fbf0dc" d="M11.800 6h2.400v18h-2.400z"></path></svg>"##,
    ),
    Icon::new(
        "wings-paper",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M11 9 1 2v8l4 1.500L2.500 13l5 3-2 2 5.500 2zM15 9l10-7v8l-4 1.500 2.500 1.500-5 3 2 2-5.500 2z"></path><path fill="#e39a00" d="M11.800 6h2.400v18h-2.400z"></path></svg>"##,
    ),
    Icon::new(
        "wings-plain",
        r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M11 9 1 2v8l4 1.500L2.500 13l5 3-2 2 5.500 2zM15 9l10-7v8l-4 1.500 2.500 1.500-5 3 2 2-5.500 2z"></path><path fill="currentColor" d="M11.800 6h2.400v18h-2.400z"></path></svg>"##,
    ),
]);
