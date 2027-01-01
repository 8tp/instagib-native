//! The bundled faces and the order in which other fonts step in.

use parley::fontique::{Blob, Collection, CollectionOptions, FontInfoOverride, SourceCache};
use parley::{FontContext, FontFamily, FontFamilyName, GenericFamily};
use std::borrow::Cow;
use std::sync::Arc;

macro_rules! font {
    ($file:literal) => {
        include_bytes!(concat!("../../../../assets/fonts/", $file))
    };
}

static BIG: &[u8] = font!("ArenaBig.ttf");
static READING: &[u8] = font!("SofiaSansCondensed-ExtraBold.ttf");

/// The voices of the design, and what an app brings along.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Face {
    /// Arena Big, capitals only: titles and large figures.
    Display,
    /// Sofia Sans Condensed: everything you read.
    #[default]
    Body,
    /// The same again; aimperion has a third face here.
    Mono,
    /// Families an app registered with `TextEngine::add_font`, as a CSS list: each letter comes
    /// from the first that has it.
    Own(&'static str),
}

pub(crate) fn font_context(system_fonts: bool) -> FontContext {
    let mut collection = Collection::new(CollectionOptions {
        shared: false,
        system_fonts,
    });
    for (name, data) in [("Arena Big", BIG), ("Sofia Sans Condensed", READING)] {
        register(&mut collection, name, data);
    }
    FontContext {
        collection,
        source_cache: SourceCache::default(),
    }
}

/// The file is read where it is: nothing is copied.
pub(crate) fn register(to: &mut Collection, name: &str, data: &'static [u8]) {
    let named = FontInfoOverride {
        family_name: Some(name),
        ..Default::default()
    };
    to.register_fonts(Blob::new(Arc::new(data)), Some(named));
}

/// BIZ UDPGothic is not bundled here; without it the system's own faces draw Japanese.
/// Latin faces first, so digits keep their shape in Japanese. The system face draws Cyrillic
/// before BIZ UDPGothic can draw it wide. Where there is `kana` ours comes first: the system face
/// of a Linux may be a Chinese one. Anything left goes to the system's per-script choice.
pub(crate) fn stack(face: Face, kana: bool) -> FontFamily<'static> {
    const JA: FontFamilyName<'static> = FontFamilyName::named("BIZ UDPGothic");
    const UI: FontFamilyName<'static> = FontFamilyName::Generic(GenericFamily::SystemUi);
    const SOFIA: &str = "Sofia Sans Condensed";
    const TEXT: FontFamilyName<'static> = FontFamilyName::named(SOFIA);
    const fn both(first: &'static str) -> [[FontFamilyName<'static>; 4]; 2] {
        const fn named(name: &'static str) -> FontFamilyName<'static> {
            FontFamilyName::named(name)
        }
        [[named(first), TEXT, UI, JA], [named(first), TEXT, JA, UI]]
    }
    const DISPLAY: &[[FontFamilyName<'static>; 4]; 2] = &both("Arena Big");
    const BODY: &[[FontFamilyName<'static>; 4]; 2] = &both(SOFIA);
    let of = match face {
        Face::Display => DISPLAY,
        Face::Body | Face::Mono => BODY,
        Face::Own(families) => return FontFamily::Source(Cow::Borrowed(families)),
    };
    FontFamily::List(Cow::Borrowed(&of[usize::from(kana)]))
}

/// Kana, the characters, their punctuation and the wide forms of others.
pub(crate) fn is_japanese(c: char) -> bool {
    matches!(c, '\u{3000}'..='\u{30ff}' | '\u{31f0}'..='\u{31ff}' | '\u{3400}'..='\u{4dbf}'
        | '\u{4e00}'..='\u{9fff}' | '\u{f900}'..='\u{faff}' | '\u{ff00}'..='\u{ffef}')
}
