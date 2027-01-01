//! What pays for a case: what costs nothing first, today's before the ones that keep.
//! `src/screens/case/purse.ts`.

use serde::Deserialize;

use super::deck::Kind;
use crate::till::Pay;

/// `GET /cases`.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Cases {
    pub cases: Vec<Kind>,
    pub credits: u64,
    pub free_rolls: u32,
    /// Today's free one is still there.
    pub daily_available: bool,
}

/// What the server has said there is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Purse {
    pub coins: u64,
    pub rolls: u32,
    pub daily: bool,
}

impl Purse {
    pub fn of(c: &Cases) -> Purse {
        Purse { coins: c.credits, rolls: c.free_rolls, daily: c.daily_available }
    }

    /// Free ones of this kind: never for the Vault.
    pub fn waiting(&self, k: &Kind) -> u32 {
        if k.premium { 0 } else { self.rolls + u32::from(self.daily) }
    }

    pub fn pays(&self, k: &Kind) -> Pay {
        match self {
            _ if k.premium => Pay::Credits,
            Purse { daily: true, .. } => Pay::Daily,
            Purse { rolls: 1.., .. } => Pay::Roll,
            _ => Pay::Credits,
        }
    }

    /// The page may know less than the server: today's was opened in another window, or the day
    /// turned over. After a refusal: what to try instead, and never coins for one that was to be
    /// free. `now`: what the server said there is when it was asked again.
    pub fn instead(&mut self, now: Option<&Cases>, k: &Kind, tried: Pay, error: &str) -> Option<Pay> {
        if let Some(now) = now {
            *self = Purse::of(now);
        }
        match error {
            "daily_used" => self.daily = false,
            "no_rolls" => self.rolls = 0,
            _ => return None,
        }
        Some(self.pays(k)).filter(|next| *next != Pay::Credits && *next != tried)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cases::deck::tests::kind;

    #[test]
    fn what_is_free_pays_first_and_never_for_the_vault() {
        let all = Purse { coins: 900, rolls: 2, daily: true };
        let (hat, vault) = (kind("hat"), kind("vault"));
        assert_eq!((all.waiting(&hat), all.pays(&hat)), (3, Pay::Daily));
        assert_eq!((all.waiting(&vault), all.pays(&vault)), (0, Pay::Credits));
        assert_eq!(Purse { daily: false, ..all }.pays(&hat), Pay::Roll);
        assert_eq!(Purse { daily: false, rolls: 0, ..all }.pays(&hat), Pay::Credits);
    }

    #[test]
    fn a_free_one_that_is_gone_never_costs_coins() {
        let hat = kind("hat");
        let told = |rolls, daily| Cases { credits: 900, free_rolls: rolls, daily_available: daily, ..Cases::default() };
        let start = Purse { coins: 900, rolls: 1, daily: true };
        // Today's was opened elsewhere, one that keeps is left: that one.
        let mut p = start;
        assert_eq!(p.instead(Some(&told(1, false)), &hat, Pay::Daily, "daily_used"), Some(Pay::Roll));
        // Nothing free is left: the player has to say yes to the price.
        let mut p = start;
        assert_eq!(p.instead(Some(&told(0, false)), &hat, Pay::Daily, "daily_used"), None);
        assert_eq!(p.pays(&hat), Pay::Credits);
        // Another reason, or nobody answered: never a second one.
        let mut p = start;
        assert_eq!(p.instead(None, &hat, Pay::Daily, "timeout"), None);
        assert_eq!(p, start);
    }
}
