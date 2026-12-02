//! Day 2, "Fulminating Farmland": how far does the robot travel along its program?
//!
//! The waypoints repeat `roygbv`, and the robot starts on red. Each instruction is a colour:
//! the robot walks forward to the next waypoint of that colour. The total distance is the answer.
//!
//! Part 1 walks the program in the order it is written. Part 2 rearranges it, so each move is as
//! long as possible. Both parts share four Systems and differ only in the picker:
//!
//! ```text
//! host text ─▶ [Parser] ──instructions──▶ [Picker] ──go / pick / empty──▶ [Walker] ─▶ host (total)
//!                 │                          ▲   │                          │
//!                 │                          └───┴────── want(at) ──────────┘
//!                 └──────── report (bad character) ──────────────────────────▶ host
//! ```
//!
//! The Walker asks the picker for the next colour from wherever it stands. The picker is the
//! only part-specific System: `InOrderPicker` for part 1, `FurthestPicker` for part 2.

use std::{collections::VecDeque, fmt};

use crate::systems::{Behavior, Effects, Inbox, Port, Runner};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Day02Error {
    /// The byte at this offset (0-based, counting every byte) is not a waypoint colour.
    BadColour { offset: u64 },
    /// The Systems produced something other than exactly one report. A wiring bug.
    UnexpectedReports(usize),
}

impl fmt::Display for Day02Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadColour { offset } => {
                write!(f, "byte {offset} is not a waypoint colour (r, o, y, g, b or v)")
            },
            Self::UnexpectedReports(n) => write!(f, "expected one report, got {n}"),
        }
    }
}

impl std::error::Error for Day02Error {}

/// Which part of the puzzle to solve.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// Walk the program in the order it is written.
    One,
    /// Rearrange the program so every move is as long as possible.
    Two,
}

const IN: Port = 0;

// Parser's outbound ports.
const PARSER_OUT_INSTRUCTIONS: Port = 0; // coupled to the picker
const PARSER_OUT_REPORT: Port = 1; // left open: reaches the host

// Picker's inbound ports, and its outbound port.
const PICKER_IN_PROGRAM: Port = 0; // from the Parser
const PICKER_IN_WANTS: Port = 1; // from the Walker
const PICKER_OUT_REPLIES: Port = 0; // to the Walker

// Walker's outbound ports.
const WALKER_OUT_WANT: Port = 0; // coupled to the picker
const WALKER_OUT_REPORT: Port = 1; // left open: reaches the host

/// The waypoint colours in the order they repeat. Index 0 (red) is where the robot starts.
const WAYPOINTS: &[u8] = b"roygbv";
const COLOURS: u64 = WAYPOINTS.len() as u64;

const TAG_INSTRUCTION: u8 = 1;
const TAG_END: u8 = 2;
const TAG_WANT: u8 = 3;
const TAG_GO: u8 = 4;
const TAG_PICK: u8 = 5;
const TAG_EMPTY: u8 = 6;

const TAG_TOTAL: u8 = 10;
const TAG_MALFORMED: u8 = 11;

/// Solve one part for the whole program, delivered as one message to the Parser.
///
/// # Errors
///
/// Returns [`Day02Error::BadColour`] at the first byte that is not a waypoint colour.
pub fn solve(part: Part, input: &[u8]) -> Result<u64, Day02Error> {
    let mut grid = Runner::new();
    let parser = grid.add(Parser);
    let picker = match part {
        Part::One => grid.add(InOrderPicker::default()),
        Part::Two => grid.add(FurthestPicker::default()),
    };
    let walker = grid.add(Walker::default());
    grid.couple((parser, PARSER_OUT_INSTRUCTIONS), (picker, PICKER_IN_PROGRAM));
    grid.couple((walker, WALKER_OUT_WANT), (picker, PICKER_IN_WANTS));
    grid.couple((picker, PICKER_OUT_REPLIES), (walker, IN));

    grid.deliver(parser, IN, input.to_vec());
    grid.run();

    let reports: Vec<Report> = grid
        .take_external()
        .iter()
        .filter_map(|emission| Report::decode(&emission.payload))
        .collect();
    match reports.as_slice() {
        [Report::Total(total)] => Ok(*total),
        [Report::Malformed { offset }] => Err(Day02Error::BadColour { offset: *offset }),
        other => Err(Day02Error::UnexpectedReports(other.len())),
    }
}

/// Messages on the couplings between the Parser, the picker, and the Walker.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Msg {
    /// Parser → picker: the colour index (0 = red) of the next instruction in the program.
    Instruction(u64),
    /// Parser → picker: the program is complete.
    End,
    /// Walker → picker: the robot now stands on this colour and needs its next colour.
    Want(u64),
    /// Picker → Walker: the program is ready, so ask for the first colour.
    Go,
    /// Picker → Walker: go to this colour next.
    Pick(u64),
    /// Picker → Walker: there are no colours left.
    Empty,
}

impl Msg {
    fn encode(&self) -> Vec<u8> {
        match *self {
            Self::Instruction(colour) => with_colour(TAG_INSTRUCTION, colour),
            Self::End => vec![TAG_END],
            Self::Want(at) => with_colour(TAG_WANT, at),
            Self::Go => vec![TAG_GO],
            Self::Pick(colour) => with_colour(TAG_PICK, colour),
            Self::Empty => vec![TAG_EMPTY],
        }
    }

    fn decode(bytes: &[u8]) -> Option<Self> {
        let (&tag, body) = bytes.split_first()?;
        match (tag, body.len()) {
            (TAG_INSTRUCTION, 8) => Some(Self::Instruction(read_u64(body))),
            (TAG_END, 0) => Some(Self::End),
            (TAG_WANT, 8) => Some(Self::Want(read_u64(body))),
            (TAG_GO, 0) => Some(Self::Go),
            (TAG_PICK, 8) => Some(Self::Pick(read_u64(body))),
            (TAG_EMPTY, 0) => Some(Self::Empty),
            _ => None,
        }
    }
}

fn with_colour(tag: u8, colour: u64) -> Vec<u8> {
    let mut out = vec![tag];
    put_u64(&mut out, colour);
    out
}

/// Reports leaving the Grid. Parser and Walker each emit one kind.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Report {
    Total(u64),
    Malformed { offset: u64 },
}

impl Report {
    fn encode(&self) -> Vec<u8> {
        let mut out = Vec::new();
        match *self {
            Self::Total(total) => {
                out.push(TAG_TOTAL);
                put_u64(&mut out, total);
            },
            Self::Malformed { offset } => {
                out.push(TAG_MALFORMED);
                put_u64(&mut out, offset);
            },
        }
        out
    }

    fn decode(bytes: &[u8]) -> Option<Self> {
        let (&tag, body) = bytes.split_first()?;
        match (tag, body.len()) {
            (TAG_TOTAL, 8) => Some(Self::Total(read_u64(body))),
            (TAG_MALFORMED, 8) => Some(Self::Malformed { offset: read_u64(body) }),
            _ => None,
        }
    }
}

/// Reads the program into instructions. It holds no state: each byte is read in one step.
struct Parser;

impl Behavior for Parser {
    fn handle(&mut self, inbox: &Inbox, out: &mut Effects) {
        for (offset, &byte) in inbox.payload.iter().enumerate() {
            if byte.is_ascii_whitespace() {
                continue;
            }
            let Some(colour) = WAYPOINTS.iter().position(|&c| c == byte) else {
                // A bad byte stops the program. No `End` follows, so the picker never releases
                // the Walker and no distance is reported for a partial program.
                let offset = offset as u64;
                out.emit(PARSER_OUT_REPORT, Report::Malformed { offset }.encode());
                return;
            };
            out.emit(PARSER_OUT_INSTRUCTIONS, Msg::Instruction(colour as u64).encode());
        }
        out.emit(PARSER_OUT_INSTRUCTIONS, Msg::End.encode());
    }
}

/// Part 1: hands out the instructions in the order they were written. It holds the unread
/// program and ignores where the robot stands.
#[derive(Default)]
struct InOrderPicker {
    queue: VecDeque<u64>,
}

impl Behavior for InOrderPicker {
    fn handle(&mut self, inbox: &Inbox, out: &mut Effects) {
        match (inbox.port, Msg::decode(inbox.payload)) {
            (PICKER_IN_PROGRAM, Some(Msg::Instruction(colour))) => self.queue.push_back(colour),
            (PICKER_IN_PROGRAM, Some(Msg::End)) => {
                out.emit(PICKER_OUT_REPLIES, Msg::Go.encode());
            },
            (PICKER_IN_WANTS, Some(Msg::Want(_))) => {
                let reply = self.queue.pop_front().map_or(Msg::Empty, Msg::Pick);
                out.emit(PICKER_OUT_REPLIES, reply.encode());
            },
            (port, other) => unreachable!("picker got {other:?} on port {port}"),
        }
    }
}

/// Part 2: holds the colours still to be used, and picks the one that moves the robot furthest
/// from where it stands.
#[derive(Default)]
struct FurthestPicker {
    /// How many of each colour are left, indexed by colour.
    remaining: [u64; 6],
}

impl Behavior for FurthestPicker {
    fn handle(&mut self, inbox: &Inbox, out: &mut Effects) {
        match (inbox.port, Msg::decode(inbox.payload)) {
            (PICKER_IN_PROGRAM, Some(Msg::Instruction(colour))) => {
                self.remaining[slot(colour)] += 1;
            },
            (PICKER_IN_PROGRAM, Some(Msg::End)) => {
                out.emit(PICKER_OUT_REPLIES, Msg::Go.encode());
            },
            (PICKER_IN_WANTS, Some(Msg::Want(at))) => {
                let reply = match furthest_remaining(&self.remaining, at) {
                    Some(colour) => {
                        self.remaining[slot(colour)] -= 1;
                        Msg::Pick(colour)
                    },
                    None => Msg::Empty,
                };
                out.emit(PICKER_OUT_REPLIES, reply.encode());
            },
            (port, other) => unreachable!("picker got {other:?} on port {port}"),
        }
    }
}

/// The colour with colours left that is furthest from `at`. Each colour has a different distance
/// from `at`, so there is never a tie.
fn furthest_remaining(remaining: &[u64; 6], at: u64) -> Option<u64> {
    (0..COLOURS)
        .filter(|&colour| remaining[slot(colour)] > 0)
        .max_by_key(|&colour| distance(at, colour))
}

/// Walks the waypoints. Its state is where the robot stands and how far it has gone. It asks the
/// picker for each next colour, so it is the same in both parts.
#[derive(Default)]
struct Walker {
    /// Colour index of the waypoint the robot stands on. It starts on red.
    at: u64,
    total: u64,
}

impl Behavior for Walker {
    fn handle(&mut self, inbox: &Inbox, out: &mut Effects) {
        match Msg::decode(inbox.payload) {
            Some(Msg::Go) => out.emit(WALKER_OUT_WANT, Msg::Want(self.at).encode()),
            Some(Msg::Pick(colour)) => {
                self.total += distance(self.at, colour);
                self.at = colour;
                out.emit(WALKER_OUT_WANT, Msg::Want(self.at).encode());
            },
            Some(Msg::Empty) => out.emit(WALKER_OUT_REPORT, Report::Total(self.total).encode()),
            other => unreachable!("Walker is wired only to the picker's replies, got {other:?}"),
        }
    }
}

/// Distance from waypoint `from` to the next waypoint of colour `to`, strictly ahead of it.
/// The same colour again is a full lap of six.
const fn distance(from: u64, to: u64) -> u64 {
    match (to + COLOURS - from) % COLOURS {
        0 => COLOURS,
        steps => steps,
    }
}

/// The slot a colour index occupies in a count table.
fn slot(colour: u64) -> usize {
    usize::try_from(colour).expect("a colour index is below six")
}

fn put_u64(out: &mut Vec<u8>, value: u64) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn read_u64(bytes: &[u8]) -> u64 {
    u64::from_le_bytes(bytes.try_into().expect("callers pass exactly 8 bytes"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn part_two_of_the_puzzle_examples_gives_their_totals() {
        assert_eq!(solve(Part::Two, b"rybryb"), Ok(32));
        assert_eq!(solve(Part::Two, b"vrvbvg"), Ok(33));
        assert_eq!(solve(Part::Two, b"groovyyoyo"), Ok(55));
        assert_eq!(solve(Part::Two, b"roygbvroygbvroygbv"), Ok(103));
    }

    #[test]
    fn part_two_still_reports_a_bad_character() {
        assert_eq!(solve(Part::Two, b"roX"), Err(Day02Error::BadColour { offset: 2 }));
    }

    #[test]
    fn the_puzzle_examples_give_their_distances() {
        assert_eq!(solve(Part::One, b"obbvb"), Ok(16));
        assert_eq!(solve(Part::One, b"roygbv"), Ok(11));
        assert_eq!(solve(Part::One, b"vbgyor"), Ok(30));
        assert_eq!(solve(Part::One, b"vvvvvv"), Ok(35));
    }

    #[test]
    fn the_robot_starts_on_red_so_a_red_instruction_travels_six() {
        assert_eq!(solve(Part::One, b"r"), Ok(6));
    }

    #[test]
    fn whitespace_and_a_trailing_newline_are_ignored() {
        assert_eq!(solve(Part::One, b"obbvb\n"), Ok(16));
        assert_eq!(solve(Part::One, b"obb \nvb\n"), Ok(16));
    }

    #[test]
    fn an_empty_program_travels_nowhere() {
        assert_eq!(solve(Part::One, b""), Ok(0));
        assert_eq!(solve(Part::Two, b""), Ok(0));
    }

    #[test]
    fn a_character_that_is_not_a_colour_is_reported_with_its_offset() {
        assert_eq!(solve(Part::One, b"roX"), Err(Day02Error::BadColour { offset: 2 }));
        assert_eq!(solve(Part::One, b"Ro"), Err(Day02Error::BadColour { offset: 0 }));
    }
}
