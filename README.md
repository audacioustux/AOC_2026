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
cargo test
cargo run --release -- day01 1 path/to/your/input.txt   # part 1
cargo run --release -- day01 2 path/to/your/input.txt   # part 2
```

Put your puzzle input wherever you like; `inputs/` and `*.input.txt` are git-ignored because
inputs are personal to each AoC account.

## Layout

```
src/systems.rs   the Grid-shaped core: Behavior, Inbox, Effects, Runner (couplings, FIFO delivery)
src/day01.rs     day 1 as three Systems wired in a line, plus its tests
src/main.rs      CLI: aoc2026 <day> <input-file>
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

## Status

- Day 1, parts 1 and 2: implemented and tested. Both run against the author's own input. The
  answers are not recorded in this repo, as Advent of Code asks.
