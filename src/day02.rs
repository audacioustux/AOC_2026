//! Day 2, "Fulminating Farmland": how far does the robot travel along its program?
//!
//! The waypoints repeat `roygbv`, and the robot starts on red. Each instruction is a colour:
//! the robot walks forward to the next waypoint of that colour. The total distance is the answer.
//!
//! Two Systems, wired in a line, the same shape as day 1:
//!
//! ```text
//! host text ─▶ [Parser] ──instructions──▶ [Walker] ──total──▶ host (report)
//!                  └────── report (bad character) ──────────▶ host
//! ```

use std::fmt;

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

const IN: Port = 0;

// Parser's outbound ports.
const PARSER_OUT_INSTRUCTIONS: Port = 0; // coupled to Walker
const PARSER_OUT_REPORT: Port = 1; // left open: reaches the host

// Walker's outbound port.
const WALKER_OUT_REPORT: Port = 0; // left open: reaches the host

/// The waypoint colours in the order they repeat. Index 0 (red) is where the robot starts.
const WAYPOINTS: &[u8] = b"roygbv";
const PERIOD: u64 = WAYPOINTS.len() as u64;

const TAG_INSTRUCTION: u8 = 1;
const TAG_END: u8 = 2;

const TAG_TOTAL: u8 = 10;
const TAG_MALFORMED: u8 = 11;

/// Solve part 1 for the whole program, delivered as one message to the Parser.
///
/// # Errors
///
/// Returns [`Day02Error::BadColour`] at the first byte that is not a waypoint colour.
pub fn solve(input: &[u8]) -> Result<u64, Day02Error> {
    let mut grid = Runner::new();
    let parser = grid.add(Parser);
    let walker = grid.add(Walker::default());
    grid.couple((parser, PARSER_OUT_INSTRUCTIONS), (walker, IN));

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

/// Messages on the Parser→Walker coupling.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Msg {
    /// The colour index (0 = red) of the waypoint to walk to next.
    Instruction(u64),
    /// The program is complete; no more instructions follow.
    End,
}

impl Msg {
    fn encode(&self) -> Vec<u8> {
        match *self {
            Self::Instruction(colour) => {
                let mut out = vec![TAG_INSTRUCTION];
                put_u64(&mut out, colour);
                out
            },
            Self::End => vec![TAG_END],
        }
    }

    fn decode(bytes: &[u8]) -> Option<Self> {
        let (&tag, body) = bytes.split_first()?;
        match (tag, body.len()) {
            (TAG_INSTRUCTION, 8) => Some(Self::Instruction(read_u64(body))),
            (TAG_END, 0) => Some(Self::End),
            _ => None,
        }
    }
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
                // A bad byte stops the program. No `End` follows, so the Walker never reports
                // a distance for a partial program.
                let offset = offset as u64;
                out.emit(PARSER_OUT_REPORT, Report::Malformed { offset }.encode());
                return;
            };
            out.emit(PARSER_OUT_INSTRUCTIONS, Msg::Instruction(colour as u64).encode());
        }
        out.emit(PARSER_OUT_INSTRUCTIONS, Msg::End.encode());
    }
}

/// Walks the waypoints. Its state is where the robot stands and how far it has gone.
#[derive(Default)]
struct Walker {
    /// Colour index of the waypoint the robot stands on. It starts on red.
    at: u64,
    total: u64,
}

impl Behavior for Walker {
    fn handle(&mut self, inbox: &Inbox, out: &mut Effects) {
        match Msg::decode(inbox.payload) {
            Some(Msg::Instruction(colour)) => {
                self.total += distance(self.at, colour);
                self.at = colour;
            },
            Some(Msg::End) => {
                out.emit(WALKER_OUT_REPORT, Report::Total(self.total).encode());
            },
            other => {
                unreachable!("Walker is wired only to the Parser's instructions, got {other:?}")
            },
        }
    }
}

/// Distance from waypoint `from` to the next waypoint of colour `to`, strictly ahead of it.
/// The same colour again is a full lap of six.
const fn distance(from: u64, to: u64) -> u64 {
    match (to + PERIOD - from) % PERIOD {
        0 => PERIOD,
        steps => steps,
    }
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
    fn the_puzzle_examples_give_their_distances() {
        assert_eq!(solve(b"obbvb"), Ok(16));
        assert_eq!(solve(b"roygbv"), Ok(11));
        assert_eq!(solve(b"vbgyor"), Ok(30));
        assert_eq!(solve(b"vvvvvv"), Ok(35));
    }

    #[test]
    fn the_robot_starts_on_red_so_a_red_instruction_travels_six() {
        assert_eq!(solve(b"r"), Ok(6));
    }

    #[test]
    fn whitespace_and_a_trailing_newline_are_ignored() {
        assert_eq!(solve(b"obbvb\n"), Ok(16));
        assert_eq!(solve(b"obb \nvb\n"), Ok(16));
    }

    #[test]
    fn an_empty_program_travels_nowhere() {
        assert_eq!(solve(b""), Ok(0));
    }

    #[test]
    fn a_character_that_is_not_a_colour_is_reported_with_its_offset() {
        assert_eq!(solve(b"roX"), Err(Day02Error::BadColour { offset: 2 }));
        assert_eq!(solve(b"Ro"), Err(Day02Error::BadColour { offset: 0 }));
    }
}
