# Advent of Code 2026

This year I'm not solving Advent of Code by hand. The goal is to experiment with TheGrid's
systems model and to use TheGrid itself. The puzzles are the test material: each day's
solution is written as Systems, so it can move onto TheGrid.

Solutions are written as **Grid-shaped Systems**, following TheGrid's semantic model
(`docs/book/01-system-port-coupling.md` in the TheGrid repo): a System is a behavior plus
state; it changes only by one step on a message arriving at one of its ports; it speaks only
through couplings it was wired to. For now there is no dependency on TheGrid crates. The code
is plain Rust, with a small local runner that enforces the same rules, so the Systems can move
to TheGrid without changing their logic.

## Run

```bash
task ci:check                                           # the gate: format, clippy, tests
cargo run --release -- day01 1 path/to/your/input.txt   # day 1, part 1
cargo run --release -- day01 2 path/to/your/input.txt   # day 1, part 2
cargo run --release -- day02 1 path/to/your/input.txt   # day 2, part 1
```

Put your puzzle input wherever you like; `inputs/` and `*.input.txt` are git-ignored because
inputs are personal to each AoC account.

## Layout

```
src/systems.rs   the Grid-shaped core: Behavior, Inbox, Effects, Runner (couplings, FIFO delivery)
src/day01.rs     day 1 as three Systems wired in a line, plus its tests
src/day02.rs     day 2: four Systems, with the picker as the only part-specific one, plus its tests
src/main.rs      CLI: aoc2026 <day> <part> <input-file>
Taskfile.yml     the gate (task ci:check) and the run command
rust-toolchain.toml, rustfmt.toml, clippy.toml   copied from TheGrid (see Tooling)
```

## Day 1: Systems

```
host text ─▶ [Scanner] ──ids──▶ [Tally] ──counts──▶ [Answer] ─▶ host (report)
                 └────────── report (malformed line) ───────────▶ host
```

| System  | State               | Speaks when                         | Job                                |
|---------|---------------------|-------------------------------------|------------------------------------|
| Scanner | none                | the text arrives                    | text → IDs, then `End`; or a malformed-line report, and then nothing |
| Tally   | id → count          | an `End` arrives                    | counts each ID                     |
| Answer  | the ranking (fixed) | the counts arrive                   | three most common IDs (part 1) or three least common (part 2), multiplied |

Part 2 changes only Answer: `Part::Two` makes it rank the other way. Scanner and Tally are
shared. Ties are broken by the smaller ID. A malformed line stops the Scanner before it sends
`End`, so no answer is ever computed from a partial list.

## Day 2: Systems

```
host text ─▶ [Parser] ──instructions──▶ [Picker] ──go / pick / empty──▶ [Walker] ─▶ host (total)
                 │                         ▲  │                            │
                 │                         └──┴──────── want(at) ──────────┘
                 └──────── report (bad character) ─────────────────────────▶ host
```

| System | State | Speaks when | Job |
|--------|-------|-------------|-----|
| Parser | none | the program arrives | each colour → an instruction, then `End`; or a bad-character report, and then nothing |
| Picker | the colours not yet used (part 1: the program in order; part 2: counts by colour) | an instruction, `End`, or a `want` arrives | part 1 hands out the next colour in order; part 2 hands out the colour furthest from where the robot stands |
| Walker | where the robot stands, distance so far | `go` or a `pick` arrives | asks for the next colour; walks to it and adds the distance; on `empty`, reports the total |

The waypoints repeat `roygbv`, and the robot starts on red. An instruction walks forward to the
next waypoint of that colour. The same colour as the robot stands on is a full lap of six.
Whitespace is ignored.

Part 2 swaps only the Picker. The Walker asks the picker for each colour from wherever it stands,
so the picker can choose by the robot's position. Each colour has a different distance from the
robot, so the choice never ties.

## Model mapping (and what moves to TheGrid)

| Here (`src/systems.rs`)            | TheGrid (`rust/grid-sdk`)                                  |
|------------------------------------|------------------------------------------------------------|
| `Behavior::handle(&mut self, &Inbox, &mut Effects)` | the same method on `grid_sdk::Behavior`      |
| `Inbox { seq, payload, port }`     | `Inbox { seq: Seq, payload, port: u32 }`                   |
| `Effects::emit(port, payload)`     | `Effects::emit(cap_slot, payload)`; the slot is a source capability |
| `Runner::couple((src, out), (dst, in))` | a coupling its source System creates, with a listener capability |
| `Runner::deliver(...)` / `take_external()` | the host boundary, or an open outbound port              |

Moving a System to TheGrid means three things, and the `handle` bodies stay as they are:

1. **Ports become capability slots.** The numeric port constants in `day01.rs` are stand-ins
   for the cap slots that `couple` would grant. Those numbers must come from the wiring,
   not be written into the System.
2. **The Runner becomes a Cluster.** Systems are spawned, couplings are created, and the host
   is an edge that delivers the input and reads the reports.
3. **Durable state needs `snapshot_state` / `restore_state`.** `Tally` keeps its counts in
   fields. A batch run does not need them, but a live System does, so they must be added
   before it runs on TheGrid.

Two simplifications are deliberate for a batch solution. The whole input arrives as one
message. A TheGrid run would send a stream of messages instead, and `Scanner` would not change.
Also, `Inbox.seq` is a `u64` here and a `Seq` newtype there.

## Tooling

Follows TheGrid (`nobinalo/TheGrid`):

- `rust-toolchain.toml` pins the same dated nightly as TheGrid. `rustfmt.toml` and `clippy.toml`
  are copied from it.
- The lint levels in `Cargo.toml` are TheGrid's workspace lints, trimmed to a crate with no
  dependencies.
- `Taskfile.yml` has the same gate, `task ci:check`: format check, clippy with warnings denied,
  and tests. The `task` binary is not installed in the container this was built in, so the same
  commands were run directly.

Not copied: TheGrid's Nix flake (its build runs inside a devshell, and this crate has no flake
yet), the linker tuning in `.cargo/config.toml` (tuned for TheGrid's build machine), and
`deny.toml` (this crate has no dependencies to audit).

## Status

- Day 1, parts 1 and 2: implemented and tested.
- Day 2, parts 1 and 2: implemented and tested.

The answers to both days are not recorded in this repo, as Advent of Code asks.
