//! How people stand and sit here who are not simply walking about: names of clips that
//! `tools/export/plaza.ts` takes from the web's `pair-poses.ts` and `seat-poses.ts`.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Pose {
    Trade,
    Handshake,
    Won,
    Lost,
    Claps,
    Even,
    Seat,
    SeatPlay,
    SeatWin,
    SeatCheer,
    Board,
    BoardPlay,
    BoardWin,
    BoardCheer,
}

impl Pose {
    pub const ALL: [Pose; 14] = [
        Pose::Trade,
        Pose::Handshake,
        Pose::Won,
        Pose::Lost,
        Pose::Claps,
        Pose::Even,
        Pose::Seat,
        Pose::SeatPlay,
        Pose::SeatWin,
        Pose::SeatCheer,
        Pose::Board,
        Pose::BoardPlay,
        Pose::BoardWin,
        Pose::BoardCheer,
    ];

    pub fn sits(self) -> bool {
        Pose::ALL[6..10].contains(&self)
    }

    pub fn name(self) -> &'static str {
        match self {
            Pose::Trade => "trade",
            Pose::Handshake => "handshake",
            Pose::Won => "won",
            Pose::Lost => "lost",
            Pose::Claps => "claps",
            Pose::Even => "even",
            Pose::Seat => "seat",
            Pose::SeatPlay => "seat-play",
            Pose::SeatWin => "seat-win",
            Pose::SeatCheer => "seat-cheer",
            Pose::Board => "board",
            Pose::BoardPlay => "board-play",
            Pose::BoardWin => "board-win",
            Pose::BoardCheer => "board-cheer",
        }
    }
}
