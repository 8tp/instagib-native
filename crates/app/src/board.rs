//! Everybody in the match, the best first: on Tab, and beside the pause.

use std::collections::HashMap;
use std::sync::Arc;

use aim_ui::prelude::*;
use ig_items::Loadout;
use ig_net::message::Mode;
use ig_shell::marks::{self, Marks};
use ig_shell::{names, portrait};

use crate::kit::{self, BRIGHT, slab, symbols};
use crate::menu::{Ask, mode_name, mode_sym};
use crate::people::{Written, plain_name, written};
pub use crate::play::team_name;
use crate::play::{Game, Who};
use crate::world::map_name;

#[derive(Clone)]
pub struct Line {
    pub who: Who,
    pub name: String,
    pub skin: usize,
    pub kills: u32,
    pub deaths: u32,
    /// The share of their shots that hit, which only a server counts for the others.
    pub accuracy: Option<f32>,
    /// Our longest run of kills. Nobody else's is known.
    pub streak: Option<u32>,
    pub ping: Option<u16>,
    pub bot: bool,
    pub team: Option<u8>,
    /// The colour and the font of their name, and what stands beside it.
    pub written: Written,
    pub marks: Marks,
    /// Their head as it is, by the name of its picture, once [`Heads`] had the line.
    pub head: Arc<str>,
}

impl Line {
    pub fn me(&self) -> bool {
        self.who == Who::Me
    }
}

/// What the robots of a team are painted in: red, blue.
const TEAM_PAINT: [u32; 2] = [0x00CF_4A3A, 0x003F_78B8];

pub const RED: Color = kit::BAD;
pub const BLUE: Color = kit::GOOD;

pub fn team_color(team: u8) -> Color {
    if team == 0 { RED } else { BLUE }
}

/// The best first.
pub fn lines(game: &Game) -> Vec<Line> {
    let share = |(shots, hits): (u32, u32)| (shots > 0).then(|| hits as f32 / shots as f32);
    let ours = |line: Line| Line { accuracy: share((game.shots, game.hits)), streak: Some(game.medals.best), ..line };
    let teams = game.teams();
    let mut lines: Vec<Line> = match game.line.as_ref().filter(|_| !game.practising()) {
        Some(line) => {
            let of = |p: &ig_net::Profile| {
                let (kills, deaths, ping) = line.scores.get(&p.id).copied().unwrap_or_default();
                let who = if line.me == Some(p.id) { Who::Me } else { Who::Peer(p.id) };
                let one = Line {
                    who,
                    name: plain_name(&p.name).into(),
                    skin: game.skin(who),
                    kills: kills.into(),
                    deaths: deaths.into(),
                    accuracy: share(line.tally(&p.id)),
                    streak: None,
                    ping: (!p.bot).then_some(ping),
                    bot: p.bot,
                    team: p.team.filter(|_| teams),
                    written: written(&p.looks),
                    marks: [p.admin, p.verified, p.pad],
                    head: Arc::default(),
                };
                if who == Who::Me { ours(one) } else { one }
            };
            line.profiles.values().map(of).collect()
        }
        None => {
            let us = Line {
                who: Who::Me,
                name: game.name(Who::Me),
                skin: game.skin(Who::Me),
                kills: game.frags.into(),
                deaths: game.deaths.into(),
                accuracy: None,
                streak: None,
                ping: None,
                bot: false,
                team: game.team(),
                written: Written::default(),
                marks: [false; 3],
                head: Arc::default(),
            };
            let bots = game.bots().iter().enumerate().map(|(i, b)| Line {
                who: Who::Bot(i),
                name: b.name.clone(),
                skin: game.skin(Who::Bot(i)),
                kills: b.frags,
                deaths: b.deaths,
                accuracy: share((b.shots, b.hits)),
                bot: true,
                team: b.brain.team,
                ..us.clone()
            });
            std::iter::once(ours(us.clone())).chain(bots).collect()
        }
    };
    let order = |a: &Line, b: &Line| {
        (b.kills.cmp(&a.kills))
            .then(b.me().cmp(&a.me()))
            .then(a.deaths.cmp(&b.deaths))
            .then_with(|| a.name.cmp(&b.name))
    };
    lines.sort_by(order);
    lines
}

fn head(name: &str, looks: &Loadout, team: Option<u8>) -> String {
    match team {
        Some(team) => portrait::head_in(TEAM_PAINT[usize::from(team).min(1)], name, looks),
        None => portrait::head(name, looks),
    }
}

/// The heads of everybody on the board. Their names say all that is to be seen and take a while to write:
/// one is good for as long as its owner looks the same.
#[derive(Default)]
pub struct Heads(HashMap<Who, Head>);

struct Head {
    name: Arc<str>,
    team: Option<u8>,
    looks: Loadout,
    head: Arc<str>,
}

impl Heads {
    pub fn on<'a>(&mut self, lines: &mut [Line], looks: impl Fn(Who) -> Option<&'a Loadout>) {
        let bare = Loadout::default();
        self.0.retain(|who, _| lines.iter().any(|l| l.who == *who));
        for l in lines {
            let looks = looks(l.who).unwrap_or(&bare);
            let same = |h: &&Head| *h.name == *l.name && h.team == l.team && h.looks == *looks;
            l.head = match self.0.get(&l.who).filter(same) {
                Some(known) => known.head.clone(),
                None => {
                    let head: Arc<str> = head(&l.name, looks, l.team).into();
                    let (name, looks) = ((*l.name).into(), looks.clone());
                    self.0.insert(l.who, Head { name, team: l.team, looks, head: head.clone() });
                    head
                }
            };
        }
    }
}

/// The kills of a team, with those of players who have left.
pub fn team_kills(game: &Game, lines: &[Line], team: u8) -> u32 {
    let base = game.line.as_ref().and_then(|l| l.rules.team_base).map_or(0, |b| b[usize::from(team).min(1)]);
    base + lines.iter().filter(|l| l.team == Some(team)).map(|l| l.kills).sum::<u32>()
}

pub fn rules(game: &Game) -> String {
    match game.frag_limit() {
        0 => mode_name(game.mode()).into(),
        limit => format!("{}, first to {limit}", mode_name(game.mode())),
    }
}

/// The same kills are the same place, and the next number is left out: 1, 2, 2, 4.
pub fn place_of(line: &Line, all: &[Line]) -> usize {
    1 + all.iter().filter(|l| l.kills > line.kills).count()
}

/// How wide each column is: place, robot and name, kills, deaths, accuracy, streak, and ping when
/// there is a server. In a team's table there is room for fewer.
const WITH_PING: [f32; 7] = [68.0, 400.0, 96.0, 86.0, 100.0, 110.0, 92.0];
const WITHOUT: [f32; 7] = [68.0, 440.0, 100.0, 96.0, 112.0, 136.0, 0.0];
const TEAM: [f32; 7] = [0.0, 226.0, 58.0, 72.0, 88.0, 0.0, 0.0];
const NAMES: [&str; 4] = ["Deaths", "Accuracy", "Best streak", "Ping"];
/// Kept free at the right end of a row, and at the sides of the board.
const END: f32 = 12.0;
const SIDE: f32 = 8.0;

/// What the board has to know of the match for each row.
struct Rows<'a> {
    /// Whose kills say who has which place.
    all: &'a [Line],
    widths: [f32; 7],
    /// Rows that have to fit below each other.
    most: usize,
    /// What counts.
    counts: &'static str,
    /// The pointer is here: whoever is somebody can be reported.
    live: bool,
}

/// Beside the menu of the pause, and at the same place on Tab. `live`: with the pointer. `pings`: theirs are
/// shown. Says who is to be reported.
pub fn view(
    ui: &mut Ui,
    game: &Game,
    lines: &[Line],
    clock: Option<String>,
    (live, pings): (bool, bool),
    asks: &mut Vec<Ask>,
) -> Option<Who> {
    kit::wear_match();
    let o = kit::over();
    let at = kit::room_in_match(ui);
    let wide = (at.w - 2.0 * at.edge - 388.0).min(980.0);
    let columns = |shares: [f32; 7], room: f32| {
        let total: f32 = shares.iter().sum();
        shares.map(|s| s / total * (room - END))
    };
    let mut panel = col().at(at.edge + 388.0, 36.0).width(wide).round(6.0).fill(o.solid().alpha(0.92));
    if !live {
        panel = panel.inert();
    }
    let counts = if game.mode() == Mode::Hill { "Points" } else { "Kills" };
    let mut pressed = None;
    panel.pads(0.0, 0.0, 0.0, 14.0).show(ui, |ui| {
        title(ui, game, clock);
        if !game.teams() {
            let widths = columns(if game.line.is_some() && pings { WITH_PING } else { WITHOUT }, wide - 2.0 * SIDE);
            let rows = Rows { all: lines, widths, most: lines.len(), counts, live: live && game.line.is_some() };
            col().pads(SIDE, 10.0, SIDE, 0.0).show(ui, |ui| pressed = table(ui, lines.iter(), &rows));
            return;
        }
        // Ours first.
        let mine = game.team().unwrap_or(0);
        let teams = [mine, 1 - mine].map(|t| (t, lines.iter().filter(|l| l.team == Some(t)).collect::<Vec<_>>()));
        let most = teams.iter().map(|t| t.1.len()).max().unwrap_or(0);
        let room = (wide - 12.0) / 2.0 - SIDE;
        let rows = Rows { all: lines, widths: columns(TEAM, room), most, counts, live };
        row().pads(SIDE, 8.0, SIDE, 0.0).gap(12.0).align(Align::Start).show(ui, |ui| {
            for (team, theirs) in &teams {
                col().key(team).width(room).show(ui, |ui| {
                    let color = o.teams[usize::from(*team).min(1)];
                    row().height(65.0).pads(14.0, 0.0, END, 0.0).align(Align::Center).show(ui, |ui| {
                        kit::on_panel(team_name(*team), kit::words(28.0), color).show(ui);
                        spring(ui);
                        kit::count_on_panel(team_kills(game, lines, *team), kit::big(58.0), color).show(ui);
                    });
                    block().height(3.0).fill(color).margin_bottom(4.0).leaf(ui);
                    pressed = table(ui, theirs.iter().copied(), &rows).or(pressed.take());
                });
            }
        });
    });
    match pressed? {
        Pressed::Row => {
            asks.push(Ask::Resume);
            None
        }
        Pressed::Report(who) => Some(who),
    }
}

enum Pressed {
    /// Nothing of it in particular.
    Row,
    Report(Who),
}

fn title(ui: &mut Ui, game: &Game, clock: Option<String>) {
    let o = kit::over();
    let map = &game.world.map.head.id;
    row().height(88.0).gap(18.0).show(ui, |ui| {
        kit::image(
            ui,
            block().size(160.0, 88.0).corners(Corners([
                Corner::Round(5.0),
                Corner::Square,
                Corner::Square,
                Corner::Square,
            ])),
            &format!("{map}.card"),
        );
        col().gap(5.0).show(ui, |ui| {
            let (name, style) = kit::name_big(map_name(map), 42.0);
            kit::on_panel(&name, style, o.text).show(ui);
            row().gap(8.0).show(ui, |ui| {
                kit::sym_on_picture(ui, mode_sym(game.mode()), 18.0);
                kit::on_panel(&rules(game), kit::TEXT, o.text).show(ui);
            });
        });
        spring(ui);
        if let Some(clock) = clock {
            kit::count_on_panel(clock, kit::big(58.0), o.text).margin(20.0).show(ui);
        }
    });
}

fn table<'a>(ui: &mut Ui, lines: impl Iterator<Item = &'a Line>, rows: &Rows) -> Option<Pressed> {
    let o = kit::over();
    let (Rows { all, widths, .. }, n) = (rows, rows.most as f32);
    let (gap, high) = if rows.most > 8 { (4.0, ((640.0 - 4.0 * n) / n).min(40.0)) } else { (6.0, 60.0) };
    row().height(18.0).margin_bottom(6.0).pads(0.0, 0.0, END, 0.0).show(ui, |ui| {
        block().width(widths[0] + widths[1]).leaf(ui);
        let names = std::iter::once(rows.counts).chain(NAMES);
        for (name, width) in names.zip(&widths[2..]).filter(|(_, w)| **w > 0.0) {
            row().key(name).width(*width).justify(Justify::End).show(ui, |ui| {
                kit::on_panel(name, kit::words(16.5), o.dim).show(ui);
            });
        }
    });
    // Nobody has a place before the first kill.
    let played = all.len() > 1 && all.iter().any(|l| l.kills > 0);
    let mut pressed = None;
    col().gap(gap).show(ui, |ui| {
        for l in lines {
            pressed = one(ui, l, played.then(|| place_of(l, all)), rows, high).or(pressed.take());
        }
    });
    pressed
}

fn one(ui: &mut Ui, l: &Line, nth: Option<usize>, rows: &Rows, high: f32) -> Option<Pressed> {
    let o = kit::over();
    let widths = &rows.widths;
    let low = high < 60.0;
    let size = |tall: f32, k: f32| if low { tall * k } else { tall };
    let fill = o.text.alpha(if l.me() { 0.2 } else { 0.09 });
    let id = Id::global(("who", l.who));
    let mut el = row().id(id).height(high).round(4.0).fill(fill).pads(0.0, 0.0, END, 0.0);
    let suspect = rows.live && !l.bot;
    if rows.live {
        el = el.clickable_only().cursor(Default::default());
    }
    let hovered = suspect && ui.peek(id).hovered;
    let mut reported = false;
    let whole = el.show(ui, |ui| {
        if l.me() {
            block().at(0.0, 0.0).size(5.0, high).fill(o.mark).leaf(ui);
        }
        let teams = widths[0] == 0.0;
        if !teams {
            row().width(widths[0]).center().show(ui, |ui| match nth {
                Some(nth @ 1..=3) => place(ui, nth, size(58.0, 0.69), true),
                Some(nth) => _ = kit::count_on_panel(nth, kit::big(size(36.8, 0.76)), o.text).show(ui),
                None => {}
            });
        }
        row().width(widths[1]).height(high).show(ui, |ui| {
            // The box it stands in, higher than the line.
            let (x, w) = match (teams, low) {
                (true, _) => (2.0, 60.0),
                (false, false) => (6.0, 78.0),
                (false, true) => (16.0, 56.0),
            };
            let (name_at, tall) = (if teams { 64.0 } else { 94.0 }, high + if low { 10.0 } else { 15.0 });
            let head = block().at(x, high - tall).size(w, tall);
            portrait::standing(ui, head, &l.head, portrait::HEAD * tall);
            block().width(name_at).leaf(ui);
            let usual = kit::words(size(25.0, 0.88));
            let style = names::style(&mut ui.res.text, &l.name, l.written.font, usual);
            let own = l.written.color.filter(|_| !teams).map_or(o.text, |c| o.own(Color::hex(c)));
            kit::on_panel(&l.name, style, own).yields().show(ui);
            if l.marks.contains(&true) {
                let el = row().rigid().margin_left(0.3 * style.size).gap(0.12 * style.size);
                el.show(ui, |ui| marks::beside(ui, l.marks, style.size, own));
            }
            if l.bot {
                kit::on_panel("Bot", kit::TINY, o.dim).margin_left(if teams { 6.0 } else { 10.0 }).show(ui);
            }
        });
        let mut cell = |nth: usize, text: String, style: TextStyle| {
            row().key(nth).width(widths[nth]).justify(Justify::End).show(ui, |ui| {
                kit::count_on_panel(text, style, o.text).show(ui);
            });
        };
        let none = || "–".to_owned();
        let small = kit::words(22.0);
        cell(2, l.kills.to_string(), kit::big(size(40.0, 0.82)));
        cell(3, l.deaths.to_string(), small);
        cell(4, l.accuracy.map_or_else(none, |a| format!("{:.0}%", a * 100.0)), small);
        if widths[5] > 0.0 {
            cell(5, l.streak.map_or_else(none, |s| s.to_string()), small);
        }
        if widths[6] > 0.0 {
            let el = row().width(widths[6]).gap(7.0).justify(Justify::End);
            el.show(ui, |ui| ping(ui, l.ping));
        }
        if hovered {
            row().inset(Len::Auto, 0.0, 10.0, 0.0).show(ui, |ui| {
                let word = if teams { "" } else { "Report" };
                let it = slab(word).key("report").sym(symbols::FLAG).small().pad(12.0).min_height(36.0);
                reported = it.margin_bottom(6.0).show(ui).clicked;
            });
        }
    });
    match reported {
        true => Some(Pressed::Report(l.who)),
        false => whole.clicked.then_some(Pressed::Row),
    }
}

/// Four bars as on a telephone, and how many milliseconds.
fn ping(ui: &mut Ui, ms: Option<u16>) {
    let o = kit::over();
    let Some(ms) = ms else {
        kit::on_panel("–", kit::words(22.0), o.text).show(ui);
        return;
    };
    let good = match ms {
        0..=40 => 4,
        41..=80 => 3,
        81..=130 => 2,
        _ => 1,
    };
    ui.canvas(block().size(22.0, 17.0), |p, size| {
        for i in 0..4 {
            let h = 5.0 + 4.0 * i as f32;
            p.fill(rect(i as f32 * 6.0, size.y - h, 4.0, h), if i < good { o.text } else { o.text.alpha(0.3) });
        }
    });
    kit::count_on_panel(ms, kit::words(19.0), o.text).show(ui);
}

/// The badge of a place. It reaches an eighth beyond its box on every side.
pub fn place(ui: &mut Ui, nth: usize, size: f32, small: bool) {
    place_on(ui, "hud", nth, size, small);
}

/// `ground`: what its middle is like, "hud" as the panels of a match or "menu" as everywhere else.
pub fn place_on(ui: &mut Ui, ground: &str, nth: usize, size: f32, small: bool) {
    let ink = if ground == "hud" { BRIGHT } else { kit::CREAM };
    let kind = nth.clamp(1, 4);
    let name = format!("place-{kind}-{ground}");
    let id = ui.res.images.get(&name);
    let digits = nth.to_string();
    ui.canvas(block().size(size, size).rigid(), |p, _| {
        let far = size * 0.125;
        p.image(id, rect(-far, -far, size + 2.0 * far, size + 2.0 * far), Corners::SQUARE, 1.0);
        // On a grid of 240: how large the number is and where it stands.
        let k = size / 240.0;
        let (mut tall, mut foot) = ([130.0, 122.0, 117.0, 127.0][kind - 1], [169.0, 161.0, 165.0, 165.0][kind - 1]);
        if small {
            (tall, foot) = (tall * 1.3, foot + 8.0);
        }
        if nth > 9 {
            (tall, foot) = (tall * 0.72, foot - 10.0);
        }
        let style = kit::big(tall * k);
        let end = kit::big(tall * k * 0.44);
        let word = match nth {
            1 => "ST",
            2 => "ND",
            3 => "RD",
            _ => "TH",
        };
        let w = p.number_width(&digits, style);
        let more = if small { 0.0 } else { p.number_width(word, end) + 2.0 };
        let x = size / 2.0 - (w + more) / 2.0;
        let y = foot * k;
        p.number(&digits, style, vec2(x, y - style.size * RISE), ink);
        if !small {
            p.number(word, end, vec2(x + w + 2.0, y - end.size * RISE), ink);
        }
    });
}

/// Of the big face: from the top of a line to the feet of its letters, as a share of its size.
const RISE: f32 = 0.85;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_has_as_many_kills_shares_the_place() {
        let line = |kills| Line {
            who: Who::Bot(0),
            name: String::new(),
            skin: 0,
            kills,
            deaths: 0,
            accuracy: None,
            streak: None,
            ping: None,
            bot: true,
            team: None,
            written: Written::default(),
            marks: [false; 3],
            head: Arc::default(),
        };
        let all = [9, 7, 7, 2].map(line);
        assert_eq!(all.each_ref().map(|l| place_of(l, &all)), [1, 2, 2, 4]);
    }

    #[test]
    fn a_head_is_named_anew_only_when_it_looks_different() {
        let against = crate::bots::Against { mode: Mode::Ffa, bots: 2, skill: 1 };
        let game = Game::offline("causeway", against, 3).unwrap();
        let (mut heads, plain) = (Heads::default(), Loadout::default());
        let hat: Loadout = serde_json::from_str(r#"{ "hat": { "d": "hat.cap" } }"#).unwrap();
        let mut of = |looks: &Loadout| {
            let mut all = lines(&game);
            heads.on(&mut all, |who| (who == Who::Me).then_some(looks));
            all.into_iter().find(Line::me).unwrap().head
        };
        let bare = of(&plain);
        assert!(Arc::ptr_eq(&bare, &of(&plain)) && bare.starts_with("head-"));
        assert!(of(&hat).contains("hat.cap"));
        assert_eq!(of(&plain), bare);
    }
}
