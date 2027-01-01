//! What the web game and its server have written down about the Drive-in: places, rules, days and words
//! (`tools/export/plaza-words.ts`). Read once.

use std::collections::HashMap;
use std::sync::OnceLock;

use ig_items::{Item, Slot, Tier};
use ig_sim::{Aabb, Vec3};
use serde::{Deserialize, Deserializer};
use serde_json::Value;

use crate::folk::day::{Day, Motion};

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
pub struct Spot {
    pub at: Vec3,
    pub yaw: f64,
}

/// Something flat: its middle, which way it looks, and its size.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
pub struct Sign {
    pub at: Vec3,
    pub yaw: f64,
    pub w: f64,
    pub h: f64,
}

/// At one of the machines: the floor under the hips.
#[derive(Clone, Debug, Deserialize)]
pub struct Seat {
    pub at: Vec3,
    pub yaw: f64,
    /// Which machine.
    pub game: String,
    /// No stool: one stands there.
    pub stand: bool,
    pub screen: Option<Sign>,
    /// Where its light goes on while somebody plays.
    pub lamp: Option<Vec3>,
}

/// What a resident does all day.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Habit {
    Sweep,
    Stroll,
    Dance,
    Tea,
    Rail,
    Wall,
    Deal,
    Sit,
}

/// One of our own robots who lives there.
#[derive(Clone, Debug, Deserialize)]
pub struct Resident {
    pub name: String,
    pub looks: Value,
    pub habit: Habit,
    pub day: Day,
}

/// How the broom goes along.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Broom {
    Hold,
    Sweep,
}

/// A motion of a resident, in layers from the bottom up. The numbers are of the clips in
/// `assets/plaza/folk.pack`.
#[derive(Clone, Debug, Deserialize)]
pub struct Moves {
    /// On top of walking and standing.
    pub legs: bool,
    pub always: Vec<u16>,
    /// Starts with the motion.
    pub once: Option<u16>,
    /// Looks round, over all of that.
    pub look: bool,
    pub broom: Option<Broom>,
}

/// While a case battle goes on near by.
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Watching {
    pub go: Motion,
    pub stand: Motion,
    pub glad: Motion,
    pub clap: Motion,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Course {
    #[serde(deserialize_with = "one_box")]
    pub start: Aabb,
    #[serde(deserialize_with = "boxes")]
    pub gates: Vec<Aabb>,
    #[serde(deserialize_with = "one_box")]
    pub finish: Aabb,
    /// Milliseconds: bronze, silver, gold.
    pub medals: [f64; 3],
}

#[derive(Clone, Debug, Deserialize)]
pub struct Secret {
    pub id: String,
    #[serde(deserialize_with = "one_box")]
    pub area: Aabb,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Pot {
    #[serde(flatten)]
    pub sign: Sign,
    pub game: String,
}

/// The hall the machines stand in. It can be switched off.
#[derive(Clone, Debug, Deserialize)]
pub struct Hall {
    /// Where the number goes, over each kind of slot machine.
    pub pots: Vec<Pot>,
    /// On the roof: the largest of them.
    pub most: Sign,
    /// Where the balls drop.
    pub board: Sign,
    pub fountain: Vec3,
    #[serde(deserialize_with = "one_box")]
    pub room: Aabb,
    /// What fills each opening while it is off.
    #[serde(deserialize_with = "boxes")]
    pub shutters: Vec<Aabb>,
}

#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Statues {
    pub weekly: Spot,
    pub ranked: Spot,
    pub kills: Spot,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Places {
    pub look: Vec3,
    /// Where one stands at the trunk of a parked car.
    pub stalls: Vec<Spot>,
    pub statues: Statues,
    /// Who plays where.
    pub board: Sign,
    pub course: Course,
    pub secrets: Vec<Secret>,
    pub seats: Vec<Seat>,
    pub casino: Hall,
    pub residents: Vec<Resident>,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HubRules {
    pub people: u32,
    pub up: f64,
    pub down: f64,
    pub rest_ms: f64,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AskRules {
    pub reach: f64,
    /// So much farther they may be once it is under way.
    pub slack: f64,
    pub life_ms: f64,
    pub again_ms: f64,
    pub open: usize,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TradeRules {
    pub wait_ms: f64,
    /// The last page is up so long before Confirm counts.
    pub look_ms: f64,
    pub hold_ms: f64,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CornerRules {
    pub reach: f64,
    /// After a round the light stays on so long.
    pub dark_ms: f64,
    pub last_rows: usize,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BattleRules {
    pub rounds: Vec<u32>,
    pub a_day: u32,
    pub wait_ms: f64,
    pub hold_ms: f64,
    pub first_ms: f64,
    pub round_ms: f64,
    pub last_ms: f64,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CarRules {
    pub show: usize,
    pub reach: f64,
    pub in_ms: f64,
    pub off_ms: f64,
    pub again_ms: f64,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Phrase {
    pub id: String,
    pub text: String,
}

/// A car to sell from.
#[derive(Clone, Debug, Deserialize)]
pub struct Car {
    pub id: String,
    pub name: String,
    pub blurb: String,
    pub tier: Tier,
}

/// A spot of the market. `nose`: 1, if the car on it looks to +z.
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Stand {
    pub x: f64,
    pub z: f64,
    pub nose: f64,
}

/// A flat thing at a car, in its middle and so far behind it.
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Board {
    pub y: f32,
    pub w: f32,
    pub h: f32,
    #[serde(default)]
    pub z: f32,
}

/// Where the things stand on an open trunk, in metres from the middle of the car.
#[derive(Clone, Debug, Deserialize)]
pub struct Trunk {
    /// The three places.
    pub x: [f32; 3],
    pub y: f32,
    pub z: f32,
    pub tag: Board,
    pub sign: Board,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Market {
    pub spots: Vec<Stand>,
    pub show: Trunk,
    /// How far behind the middle of each car its sign stands.
    pub signs: HashMap<String, f32>,
}

/// What a number or a short word of the server is called where players read it.
#[derive(Clone, Debug, Deserialize)]
pub struct Called {
    pub games: HashMap<String, String>,
    pub modes: HashMap<String, String>,
    pub maps: HashMap<String, String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Poses {
    /// Milliseconds into "won": both arms are up.
    pub arms_up_ms: f64,
    /// Seconds: whoever has lost is sorry so long, and a draw takes so long.
    pub lets_go: f64,
    pub shrugs: f64,
    /// Two robots shake hands so far apart.
    pub shake_apart: f64,
    /// Once through, by the name of the pose.
    pub seconds: HashMap<String, f64>,
    /// Those that go on and on.
    pub loops: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct Drops {
    effects: Vec<String>,
    taunts: Vec<String>,
    sheens: Vec<String>,
    streaks: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Told {
    name: String,
    map: String,
    mode: String,
    hub: HubRules,
    ask: AskRules,
    trade: TradeRules,
    corner: CornerRules,
    battle: BattleRules,
    cars: CarRules,
    phrases: Vec<Phrase>,
    garage: Vec<Car>,
    first_car: String,
    market: Market,
    called: Called,
    poses: Poses,
    motions: Vec<Moves>,
    greeting: Vec<Motion>,
    watching: Vec<Watching>,
    drops: Drops,
    places: Places,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QualityOdds {
    pub unusual_hat: f64,
    pub unusual_hat_legendary_plus: f64,
    pub unusual_emote: f64,
    pub strange: f64,
    pub killstreak: f64,
    pub professional: f64,
}

/// A case, and what can come out of it, by tier.
#[derive(Clone, Debug)]
pub struct CaseKind {
    pub id: String,
    pub name: String,
    pub cost: i64,
    pub slots: Vec<Slot>,
    pub odds: [f64; 7],
    pub pool: Vec<&'static Item>,
    pub by_tier: [Vec<&'static Item>; 7],
}

#[derive(Debug)]
pub struct Tables {
    pub name: String,
    pub map: String,
    /// `mode` of its "joined".
    pub mode: String,
    pub hub: HubRules,
    pub ask: AskRules,
    pub trade: TradeRules,
    /// On one side of a trade.
    pub most_things: usize,
    pub corner: CornerRules,
    pub battle: BattleRules,
    pub cars: CarRules,
    pub phrases: Vec<Phrase>,
    pub garage: Vec<Car>,
    /// The one everybody has.
    pub first_car: String,
    pub market: Market,
    pub called: Called,
    pub poses: Poses,
    pub motions: Vec<Moves>,
    /// Both by [`Habit`].
    pub greeting: Vec<Motion>,
    pub watching: Vec<Watching>,
    pub places: Places,
    pub cases: Vec<CaseKind>,
    pub quality_odds: QualityOdds,
    pub drop_effects: Vec<String>,
    pub taunt_effects: Vec<String>,
    pub sheens: Vec<String>,
    pub drop_streaks: Vec<String>,
}

#[derive(Deserialize)]
struct RawBox {
    min: Vec3,
    max: Vec3,
}

fn one_box<'de, D: Deserializer<'de>>(from: D) -> Result<Aabb, D::Error> {
    RawBox::deserialize(from).map(|b| Aabb { min: b.min, max: b.max })
}

fn boxes<'de, D: Deserializer<'de>>(from: D) -> Result<Vec<Aabb>, D::Error> {
    Vec::<RawBox>::deserialize(from).map(|all| all.into_iter().map(|b| Aabb { min: b.min, max: b.max }).collect())
}

pub fn tables() -> &'static Tables {
    static ALL: OnceLock<Tables> = OnceLock::new();
    // It is part of the program, and a test reads it.
    ALL.get_or_init(|| read().expect("content.json is what the exporter writes"))
}

#[derive(Deserialize)]
struct Written {
    id: String,
    name: String,
    cost: i64,
    slots: Vec<Slot>,
    odds: HashMap<Tier, f64>,
    pool: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TradeLimits {
    max_items_per_side: usize,
}

#[derive(Deserialize)]
struct Economy {
    #[serde(rename = "QUALITY_ODDS")]
    quality: QualityOdds,
}

#[derive(Deserialize)]
struct Shelves {
    unobtainables: Vec<String>,
}

fn read() -> Result<Tables, String> {
    let all = ig_items::all();
    let mut t: Told = all.part("plaza")?;
    for r in &mut t.places.residents {
        r.day.ready();
    }
    let rare = all.part::<Shelves>("shop")?.unobtainables;
    let known = |ids: &[String]| -> Vec<&'static Item> { ids.iter().filter_map(|id| all.item(id)).collect() };
    let cases = all.part::<Vec<Written>>("cases")?;
    let case = |w: Written| {
        let pool = known(&w.pool);
        let mut by_tier: [Vec<&'static Item>; 7] =
            std::array::from_fn(|i| pool.iter().copied().filter(|d| d.tier as usize == i).collect());
        by_tier[Tier::Unobtainable as usize] = known(&rare).into_iter().filter(|d| w.slots.contains(&d.slot)).collect();
        let odds = std::array::from_fn(|i| w.odds.get(&all.tiers()[i].id).copied().unwrap_or(0.0));
        CaseKind { id: w.id, name: w.name, cost: w.cost, slots: w.slots, odds, pool, by_tier }
    };
    Ok(Tables {
        name: t.name,
        map: t.map,
        mode: t.mode,
        hub: t.hub,
        ask: t.ask,
        trade: t.trade,
        most_things: all.part::<TradeLimits>("trade")?.max_items_per_side,
        corner: t.corner,
        battle: t.battle,
        cars: t.cars,
        phrases: t.phrases,
        garage: t.garage,
        first_car: t.first_car,
        market: t.market,
        called: t.called,
        poses: t.poses,
        motions: t.motions,
        greeting: t.greeting,
        watching: t.watching,
        places: t.places,
        cases: cases.into_iter().map(case).collect(),
        quality_odds: all.part::<Economy>("economy")?.quality,
        drop_effects: t.drops.effects,
        taunt_effects: t.drops.taunts,
        sheens: t.drops.sheens,
        drop_streaks: t.drops.streaks,
    })
}
