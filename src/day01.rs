//! Day 1, "Dusty Shed": multiply together the three IDs that appear most often.
//!
//! Three Systems, wired in a line. Each has one job and one inbound port:
//!
//! ```text
//! host text ─▶ [Scanner] ──ids──▶ [Tally] ──counts──▶ [Answer] ─▶ host (report)
//!                  └──────────── report (malformed line) ────────▶ host
//! ```
//!
//! Messages are bytes, as they are at TheGrid's boundary; each System decodes its own input.

use std::collections::BTreeMap;
use std::fmt;

use crate::systems::{Behavior, Effects, Inbox, Port, Runner};

const IN: Port = 0;

// Scanner's outbound ports.
const SCANNER_OUT_IDS: Port = 0; // coupled to Tally
const SCANNER_OUT_REPORT: Port = 1; // left open: reaches the host

// Tally's outbound port.
const TALLY_OUT_COUNTS: Port = 0; // coupled to Answer

// Answer's outbound port.
const ANSWER_OUT_REPORT: Port = 0; // left open: reaches the host

const TAG_ID: u8 = 1;
const TAG_END: u8 = 2;
const TAG_COUNTS: u8 = 3;

const TAG_ANSWER: u8 = 10;
const TAG_MALFORMED: u8 = 11;
const TAG_TOO_FEW: u8 = 12;
const TAG_OVERFLOW: u8 = 13;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Day01Error {
    /// Line `line` (1-based) is not a whole number.
    MalformedLine(u64),
    /// Fewer than three distinct IDs, so there is no three most common.
    TooFewIds(u64),
    /// The product does not fit in a `u64`.
    Overflow,
    /// The Systems produced something other than exactly one report. A wiring bug.
    UnexpectedReports(usize),
}

impl fmt::Display for Day01Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MalformedLine(line) => write!(f, "line {line} is not a whole number"),
            Self::TooFewIds(n) => write!(f, "need at least 3 distinct IDs, found {n}"),
            Self::Overflow => write!(f, "the product does not fit in 64 bits"),
            Self::UnexpectedReports(n) => write!(f, "expected one report, got {n}"),
        }
    }
}

impl std::error::Error for Day01Error {}

/// Solve part 1 for the whole puzzle input, delivered as one message to the Scanner.
pub fn solve(input: &[u8]) -> Result<u64, Day01Error> {
    let mut grid = Runner::new();
    let scanner = grid.add(Scanner);
    let tally = grid.add(Tally::default());
    let answer = grid.add(Answer);
    grid.couple((scanner, SCANNER_OUT_IDS), (tally, IN));
    grid.couple((tally, TALLY_OUT_COUNTS), (answer, IN));

    grid.deliver(scanner, IN, input.to_vec());
    grid.run();

    let reports: Vec<Report> = grid
        .take_external()
        .iter()
        .filter_map(|emission| Report::decode(&emission.payload))
        .collect();
    match reports.as_slice() {
        [Report::Answer(n)] => Ok(*n),
        [Report::Malformed { line }] => Err(Day01Error::MalformedLine(*line)),
        [Report::TooFew { distinct }] => Err(Day01Error::TooFewIds(*distinct)),
        [Report::Overflow] => Err(Day01Error::Overflow),
        other => Err(Day01Error::UnexpectedReports(other.len())),
    }
}

/// Messages on the Scanner→Tally and Tally→Answer couplings.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Msg {
    /// One ID read from the list.
    Id(u64),
    /// The list is complete; no more `Id`s follow.
    End,
    /// `(id, count)` pairs, sorted by id.
    Counts(Vec<(u64, u64)>),
}

impl Msg {
    fn encode(&self) -> Vec<u8> {
        let mut out = Vec::new();
        match self {
            Msg::Id(id) => {
                out.push(TAG_ID);
                put_u64(&mut out, *id);
            }
            Msg::End => out.push(TAG_END),
            Msg::Counts(pairs) => {
                out.push(TAG_COUNTS);
                for &(id, count) in pairs {
                    put_u64(&mut out, id);
                    put_u64(&mut out, count);
                }
            }
        }
        out
    }

    fn decode(bytes: &[u8]) -> Option<Msg> {
        let (&tag, body) = bytes.split_first()?;
        match tag {
            TAG_ID if body.len() == 8 => Some(Msg::Id(read_u64(body))),
            TAG_END if body.is_empty() => Some(Msg::End),
            TAG_COUNTS if body.len() % 16 == 0 => Some(Msg::Counts(
                body.chunks_exact(16)
                    .map(|pair| (read_u64(&pair[..8]), read_u64(&pair[8..])))
                    .collect(),
            )),
            _ => None,
        }
    }
}

/// Reports leaving the Grid. Both Scanner and Answer emit these on open ports.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Report {
    Answer(u64),
    Malformed { line: u64 },
    TooFew { distinct: u64 },
    Overflow,
}

impl Report {
    fn encode(&self) -> Vec<u8> {
        let mut out = Vec::new();
        match *self {
            Report::Answer(n) => {
                out.push(TAG_ANSWER);
                put_u64(&mut out, n);
            }
            Report::Malformed { line } => {
                out.push(TAG_MALFORMED);
                put_u64(&mut out, line);
            }
            Report::TooFew { distinct } => {
                out.push(TAG_TOO_FEW);
                put_u64(&mut out, distinct);
            }
            Report::Overflow => out.push(TAG_OVERFLOW),
        }
        out
    }

    fn decode(bytes: &[u8]) -> Option<Report> {
        let (&tag, body) = bytes.split_first()?;
        match (tag, body.len()) {
            (TAG_ANSWER, 8) => Some(Report::Answer(read_u64(body))),
            (TAG_MALFORMED, 8) => Some(Report::Malformed {
                line: read_u64(body),
            }),
            (TAG_TOO_FEW, 8) => Some(Report::TooFew {
                distinct: read_u64(body),
            }),
            (TAG_OVERFLOW, 0) => Some(Report::Overflow),
            _ => None,
        }
    }
}

/// Parses the text into IDs. It holds no state: each line is read in one step.
struct Scanner;

impl Behavior for Scanner {
    fn handle(&mut self, inbox: &Inbox, out: &mut Effects) {
        for (index, raw) in inbox.payload.split(|&b| b == b'\n').enumerate() {
            match parse_id_line(raw) {
                Ok(None) => {}
                Ok(Some(id)) => out.emit(SCANNER_OUT_IDS, Msg::Id(id).encode()),
                Err(()) => {
                    // A bad record stops this stream. No `End` follows, so nothing downstream
                    // completes and no answer is produced from a partial list.
                    let line = index as u64 + 1;
                    out.emit(SCANNER_OUT_REPORT, Report::Malformed { line }.encode());
                    return;
                }
            }
        }
        out.emit(SCANNER_OUT_IDS, Msg::End.encode());
    }
}

/// Blank lines, including the empty piece after a trailing newline, are skipped.
fn parse_id_line(raw: &[u8]) -> Result<Option<u64>, ()> {
    let text = std::str::from_utf8(raw).map_err(|_| ())?.trim();
    if text.is_empty() {
        return Ok(None);
    }
    text.parse::<u64>().map(Some).map_err(|_| ())
}

/// Counts each ID. Its state is the running tally, and it speaks only when the list ends.
#[derive(Default)]
struct Tally {
    counts: BTreeMap<u64, u64>,
}

impl Behavior for Tally {
    fn handle(&mut self, inbox: &Inbox, out: &mut Effects) {
        match Msg::decode(inbox.payload) {
            Some(Msg::Id(id)) => *self.counts.entry(id).or_insert(0) += 1,
            Some(Msg::End) => {
                let pairs = self.counts.iter().map(|(&id, &n)| (id, n)).collect();
                out.emit(TALLY_OUT_COUNTS, Msg::Counts(pairs).encode());
            }
            other => unreachable!("Tally is wired only to Scanner's ID stream, got {other:?}"),
        }
    }
}

/// Answers the puzzle from the counts. It holds no state.
struct Answer;

impl Behavior for Answer {
    fn handle(&mut self, inbox: &Inbox, out: &mut Effects) {
        let Some(Msg::Counts(counts)) = Msg::decode(inbox.payload) else {
            unreachable!("Answer is wired only to Tally's counts");
        };
        out.emit(
            ANSWER_OUT_REPORT,
            three_most_common_product(counts).encode(),
        );
    }
}

/// The three most common IDs, multiplied. Ties are broken by the smaller ID, so the same
/// input always gives the same product.
fn three_most_common_product(mut counts: Vec<(u64, u64)>) -> Report {
    if counts.len() < 3 {
        return Report::TooFew {
            distinct: counts.len() as u64,
        };
    }
    counts.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    counts
        .iter()
        .take(3)
        .try_fold(1u64, |product, &(id, _)| product.checked_mul(id))
        .map_or(Report::Overflow, Report::Answer)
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

    const EXAMPLE: &[u8] =
        b"57\n57\n55\n57\n76\n78\n57\n45\n43\n78\n43\n76\n43\n78\n57\n45\n57\n76\n43\n43\n76\n";

    #[test]
    fn the_puzzle_example_gives_186276() {
        assert_eq!(solve(EXAMPLE), Ok(186_276));
    }

    #[test]
    fn trailing_spaces_and_blank_lines_are_skipped() {
        // 57 appears twice, 76 and 43 once each: 57 × 43 × 76.
        assert_eq!(solve(b"57 \n\n57\n76\n43\n\n"), Ok(186_276));
    }

    #[test]
    fn a_bad_line_is_reported_with_its_number_and_no_answer_is_given() {
        assert_eq!(
            solve(b"57\n5x\n43\n76\n"),
            Err(Day01Error::MalformedLine(2))
        );
    }

    #[test]
    fn fewer_than_three_distinct_ids_is_an_error() {
        assert_eq!(solve(b"5\n5\n5\n"), Err(Day01Error::TooFewIds(1)));
    }

    #[test]
    fn a_product_that_does_not_fit_is_an_error_not_a_wrap() {
        assert_eq!(
            solve(b"4294967296\n4294967297\n4294967298\n"),
            Err(Day01Error::Overflow)
        );
    }

    #[test]
    fn ties_are_broken_by_the_smaller_id() {
        // Counts: 9→2, 4→2, 7→2, 1→1. Top three by (count desc, id asc) are 4, 7, 9.
        assert_eq!(solve(b"9\n9\n4\n4\n7\n7\n1\n"), Ok(4 * 7 * 9));
    }
}
