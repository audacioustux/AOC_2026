use std::process::ExitCode;

use aoc2026::day01;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    let [_, day, path] = args.as_slice() else {
        eprintln!("usage: aoc2026 day01 <input-file>");
        return ExitCode::from(2);
    };

    let solve = match day.as_str() {
        "day01" => day01::solve,
        other => {
            eprintln!("unknown day: {other}");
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

    match solve(&input) {
        Ok(answer) => {
            println!("{answer}");
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("{day}: {err}");
            ExitCode::FAILURE
        }
    }
}
