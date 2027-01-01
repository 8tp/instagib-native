//! What every page here works with: the till, and what one has.

use std::sync::Arc;

use ig_desk::Trouble;
use ig_shell::{Ask, Cx};

use crate::till::Till;
use crate::wire::{INVENTORY, Inventory};

#[derive(Default)]
pub struct Counter {
    pub till: Till,
    /// None: not known yet, or `trouble`.
    pub inv: Option<Arc<Inventory>>,
    pub trouble: Option<Trouble>,
    /// What we are called: the account's name, or the one of the game's settings.
    pub name: String,
}

impl Counter {
    /// Before a page is built.
    pub fn look(&mut self, cx: &mut Cx) {
        let seen = cx.desk.get::<Inventory>(INVENTORY);
        (self.inv, self.trouble) = (seen.now, seen.trouble);
        let name = cx.desk.me().name().unwrap_or(cx.name);
        if name != self.name {
            self.name = name.to_owned();
        }
    }

    /// None: nobody knows yet.
    pub fn credits(&self) -> Option<u64> {
        self.inv.as_ref().map(|i| i.credits)
    }

    pub fn coins(&self) -> u64 {
        self.credits().unwrap_or(0)
    }
}

/// A line on top, with the sound of a refusal.
pub fn refuse(cx: &mut Cx, words: &str) {
    cx.ask(Ask::Tell(words.into()));
    cx.sound("uiError");
}

/// Something is ours now, or went well.
pub fn bought(cx: &mut Cx, words: String) {
    cx.ask(Ask::Tell(words));
    cx.sound("purchase");
}

/// Both are the same answer.
pub fn same<T>(a: &Option<Arc<T>>, b: &Option<Arc<T>>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => Arc::ptr_eq(a, b),
        (None, None) => true,
        _ => false,
    }
}
