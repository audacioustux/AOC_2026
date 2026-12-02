use std::process::ExitCode;

use aoc2026::day01::{self, Part};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    let [_, day, part, path] = args.as_slice() else {
        eprintln!("usage: aoc2026 day01 <1|2> <input-file>");
        return ExitCode::from(2);
    };

    if day != "day01" {
        eprintln!("unknown day: {day}");
        return ExitCode::from(2);
    }
    let part = match part.as_str() {
        "1" => Part::One,
        "2" => Part::Two,
        other => {
            eprintln!("unknown part: {other} (expected 1 or 2)");
            return ExitCode::from(2);
        }
    };

    let input = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(err) => {
            eprintln!("cannot read {path}: {err}");
            return ExitCode::FAILURE;
        }
    };

    match day01::solve(part, &input) {
        Ok(answer) => {
            println!("{answer}");
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("{day} part {part:?}: {err}");
            ExitCode::FAILURE
        }
    }
}
