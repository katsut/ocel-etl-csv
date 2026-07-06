# CLAUDE.md — ocel-etl-csv

Generic CSV importer: one row = one event, driven by a declarative column
mapping — the escape hatch for every tool whose history is only exportable
as CSV (kintone and friends). Binary `ocel-csv`. Concepts in
[ARCHITECTURE.md](ARCHITECTURE.md).

## Build, test, verify

```sh
cargo test
cargo clippy --all-targets -- -D warnings && cargo fmt --check
cargo run --release -- --in rows.csv --mapping mapping.json --out out.sqlite
# Shift_JIS export: add --encoding sjis
```

After changing the binary: `cargo install --path .` (studio resolves it from
PATH).

## Map

- `src/mapping.rs` — the mapping JSON: `activity` (column or fixed),
  `time` (RFC3339 + common-format auto-detect, chrono format override,
  `utcOffset`), `objects` (column → E2O with type + id prefix; empty cells
  skip and count), `attributes` (integers/floats typed), optional `eventId`
  column
- `src/import.rs` — the row loop into ocel-etl's `StagingLog` gate
- `src/main.rs` — CLI, `--encoding sjis` (encoding_rs), BOM tolerance,
  NDJSON progress

## Invariants and traps

- Empty object cells are skipped and **counted** — the report says how many
  E2O links each column dropped; nothing disappears silently.
- Japanese event-type names must survive the whole pipeline — they once
  broke ocel-rs's sqlite table-suffix mangling (fixed in ocel 0.1.5); keep
  a Japanese-named fixture in any E2E.
- Time parsing: explicit `format` beats auto-detection; naive timestamps
  combine with `utcOffset`.

## Conventions

Issue → branch → PR → CI green → squash-merge. Unpublished (PATH binary).
Design docs live in the private ocel-workspace.
