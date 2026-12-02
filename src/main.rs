use std::process::ExitCode;

use aoc2026::{day01, day02};

// The CLI's answer is its stdout, and this crate has no logging subscriber to send it to.
#[allow(clippy::disallowed_macros)]
fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    let [_, day, part, path] = args.as_slice() else {
        eprintln!("usage: aoc2026 <day01|day02> <part> <input-file>");
        return ExitCode::from(2);
    };

    let solve: fn(&[u8]) -> Result<u64, String> = match (day.as_str(), part.as_str()) {
        ("day01", "1") => |input| day01::solve(day01::Part::One, input).map_err(|e| e.to_string()),
        ("day01", "2") => |input| day01::solve(day01::Part::Two, input).map_err(|e| e.to_string()),
        ("day02", "1") => |input| day02::solve(day02::Part::One, input).map_err(|e| e.to_string()),
        ("day02", "2") => |input| day02::solve(day02::Part::Two, input).map_err(|e| e.to_string()),
        _ => {
            eprintln!("no solution yet for {day} part {part}");
            return ExitCode::from(2);
        },
    };

    let input = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(err) => {
            eprintln!("cannot read {path}: {err}");
            return ExitCode::FAILURE;
        },
    };

    match solve(&input) {
        Ok(answer) => {
            println!("{answer}");
            ExitCode::SUCCESS
        },
        Err(err) => {
            eprintln!("{day} part {part}: {err}");
            ExitCode::FAILURE
        },
    }
}
