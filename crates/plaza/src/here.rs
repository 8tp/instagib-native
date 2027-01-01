//! What the Drive-in says about itself: statues, stalls, the board, the course.

use crate::wire::{Board, Found, Heard, Joined, Run, Stall, Statue, Time};

#[derive(Debug, Default)]
pub struct Here {
    /// None: we are not in it.
    pub joined: Option<Joined>,
    pub statues: Vec<Statue>,
    pub stalls: Vec<Stall>,
    pub board: Option<Board>,
    pub times: Vec<Time>,
    /// The last word about the course.
    pub run: Option<Run>,
    /// The last thing found.
    pub found: Option<Found>,
    /// The server took us out, and why.
    pub out: Option<String>,
    /// Counts up with anything that is drawn in the world.
    pub turn: u32,
}

impl Here {
    pub fn enter(&mut self, joined: Joined) {
        *self = Here { joined: Some(joined), turn: self.turn + 1, ..Here::default() };
    }

    pub fn leave(&mut self) {
        *self = Here { out: self.out.take(), turn: self.turn + 1, ..Here::default() };
    }

    /// True: it was about this.
    pub fn hear(&mut self, heard: &Heard) -> bool {
        match heard {
            Heard::Statues { statues } => self.statues.clone_from(statues),
            Heard::Stalls { stalls } => self.stalls.clone_from(stalls),
            Heard::Board(board) => self.board = Some(board.clone()),
            Heard::Times { times } => self.times.clone_from(times),
            Heard::Run(run) => self.run = Some(run.clone()),
            Heard::Found(found) => self.found = Some(found.clone()),
            Heard::Out { why } => self.out = Some(why.clone()),
            _ => return false,
        }
        self.turn += 1;
        true
    }
}
