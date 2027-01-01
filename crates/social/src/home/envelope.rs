//! A letter that is new drops onto the envelope on Home, once. `src/juice/menu/mail.ts`.

use aim_ui::prelude::*;
use ig_shell::Cx;
use ig_shell::kit::{self, symbols};

use super::life::{Key, Thing};

/// The newest letter that has landed here, and whose it was.
const FILE: &str = "mail";
/// Home stands first, in seconds.
const AFTER: f64 = 0.3;
const DROP_MS: f64 = 560.0;
/// How far into it the envelope is hit.
const HIT: f32 = 0.42;

const DROP: [Key; 6] = [
    (0.0, 2.3, [1.0, 1.0], -16.0, 0.0),
    (0.12, 2.1, [1.0, 1.0], -14.6, 1.0),
    (HIT, 0.0, [1.16, 0.76], 0.0, 1.0),
    (0.64, 0.28, [0.96, 1.06], 5.0, 1.0),
    (0.84, 0.0, [1.07, 0.9], 0.0, 1.0),
    (1.0, 0.0, [1.0, 1.0], 0.0, 1.0),
];
const DIP: [Key; 3] =
    [(0.0, 0.0, [1.0, 1.0], 0.0, 1.0), (0.35, -0.12, [1.0, 1.0], 0.0, 1.0), (1.0, 0.0, [1.0, 1.0], 0.0, 1.0)];

#[derive(Default)]
pub struct Envelope {
    /// None: nothing can be kept here, and it would land every time.
    last: Option<(u64, String)>,
    due: Option<f64>,
    hit: Option<f64>,
    letter: Thing,
    slab: Thing,
}

impl Envelope {
    pub fn opened(&mut self, cx: &Cx) {
        self.last = cx.keep.0.is_some().then(|| cx.keep.read(FILE));
        self.due = None;
    }

    /// While Home is shown: the newest letter nobody has read, 0 for none.
    fn look(&mut self, cx: &mut Cx, who: Option<&str>, newest: u64) {
        let new = |(id, whose): &(u64, String)| who.is_some_and(|who| whose != who || *id < newest);
        if newest > 0 && self.last.as_ref().is_some_and(new) {
            if cx.now >= *self.due.get_or_insert(cx.now + AFTER) {
                let all = (newest, who.unwrap_or_default().to_owned());
                cx.keep.write(FILE, &all);
                (self.last, self.due) = (Some(all), None);
                let hit = DROP_MS * f64::from(HIT);
                self.letter.act(cx, &DROP, DROP_MS, 0.0);
                self.slab.act(cx, &DIP, 200.0, hit);
                self.hit = Some(if cx.calm { cx.now } else { cx.now + hit / 1000.0 });
            }
        } else {
            self.due = None;
        }
        if self.hit.take_if(|t| cx.now >= *t).is_some() {
            cx.sound("headLand");
        }
    }

    /// The slab of the mail. `of`: whose, and the newest letter. `mark`: what hangs at its corner.
    pub fn view(&mut self, ui: &mut Ui, cx: &mut Cx, of: (Option<&str>, u64), mark: impl FnOnce(&mut Ui)) -> bool {
        self.look(cx, of.0, of.1);
        if let Some(t) = self.due.or(self.hit) {
            ui.wake_at(t);
        }
        let high = (kit::CONTROL.size * 1.3).round();
        let holder = self.slab.wear(ui, row(), 40.0);
        let mut clicked = false;
        holder.show(ui, |ui| {
            let slab = kit::slab("").key("mail").small().pad(11.0).min_height(40.0);
            let pressed = slab.holding(ui, |ui, cloth| {
                let letter = self.letter.wear(ui, row(), high);
                letter.show(ui, |ui| kit::sym(ui, symbols::MAIL, high, cloth));
                mark(ui);
            });
            clicked = pressed.clicked;
        });
        clicked
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ig_desk::Desk;
    use ig_shell::{Ask, Keep, Lobby};

    /// Home looked at from `from` on for a second. How often a letter landed.
    fn lands(envelope: &mut Envelope, who: &str, keep: &Keep, from: f64, newest: u64) -> usize {
        let (mut asks, mut dolls, lobby) = (Vec::new(), Vec::new(), Lobby::default());
        let mut desk = Desk::pretend(Default::default());
        let (calm, fine, online, name) = (false, true, true, who);
        for frame in 0..60 {
            let now = from + f64::from(frame) / 60.0;
            let (desk, asks, dolls, lobby) = (&mut desk, &mut asks, &mut dolls, &lobby);
            let mut cx = Cx { desk, asks, dolls, keep, now, clock: 0.0, calm, fine, online, name, lobby };
            if frame == 0 {
                envelope.opened(&cx);
            }
            envelope.look(&mut cx, Some(who), newest);
        }
        asks.iter().filter(|a| matches!(a, Ask::Sound("headLand", _))).count()
    }

    #[test]
    fn a_letter_lands_once_for_each_of_us() {
        let folder = std::env::temp_dir().join(format!("ig-envelope-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let (keep, mut envelope) = (Keep(Some(folder.clone())), Envelope::default());
        let all = [
            lands(&mut envelope, "pal", &keep, 0.0, 0),
            lands(&mut envelope, "pal", &keep, 10.0, 7),
            // The program was closed in between.
            lands(&mut Envelope::default(), "pal", &keep, 20.0, 7),
            lands(&mut envelope, "pal", &keep, 30.0, 8),
            lands(&mut envelope, "other", &keep, 40.0, 8),
            lands(&mut envelope, "pal", &Keep(None), 50.0, 9),
        ];
        std::fs::remove_dir_all(&folder).unwrap();
        assert_eq!(all, [0, 1, 0, 1, 1, 0]);
    }
}
