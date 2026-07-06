# ocel-etl-csv

CSV → [OCEL 2.0](https://www.ocel-standard.org/): turn any tool's export into
an object-centric event log with a declarative column mapping. Every system
exports tables — this is the universal escape hatch when no dedicated
connector exists (ticket exports, workflow audit logs, kintone/ERP CSVs, …).

```sh
ocel-csv --in tickets.csv --mapping tickets.json --out tickets.sqlite
# Japanese exports are often Shift_JIS:
ocel-csv --in kintone.csv --mapping map.json --out log.sqlite --encoding sjis
```

One row = one event. The mapping is data, not code:

```json
{
  "name": "support-tickets",
  "activity": { "column": "action" },
  "time": { "column": "created_at", "utcOffset": "+09:00" },
  "objects": [
    { "objectType": "ticket", "column": "ticket_id", "qualifier": "subject" },
    { "objectType": "agent", "column": "assignee", "qualifier": "actor", "prefix": "@" }
  ],
  "attributes": ["priority", "channel"],
  "eventId": "id"
}
```

- **activity**: a column, or a fixed `value`
- **time**: RFC 3339 and common date-time spellings auto-detect; `format`
  (chrono pattern) overrides; naive times are interpreted at `utcOffset`
- **objects**: one E2O link per entry; empty cells skip the link and are
  counted, never silently dropped
- **attributes**: copied onto the event; integers/floats are typed when they
  parse, and conflicting types degrade to text at the validation gate
- the output passes OCEL 2.0 validation or the import fails loudly, naming
  the row

The result opens directly in
[ocel-studio](https://github.com/katsut/ocel-studio) or any OCEL 2.0 tool.

## The ocel family

| Layer | Repo | License |
|---|---|---|
| Core model, I/O, validation | [ocel-rs](https://github.com/katsut/ocel-rs) (crates.io: [`ocel`](https://crates.io/crates/ocel)) | MIT |
| ETL engine (StagingLog → OCEL) | [ocel-etl](https://github.com/katsut/ocel-etl) | MIT |
| Backlog connector | [ocel-etl-backlog](https://github.com/katsut/ocel-etl-backlog) | MIT |
| GitHub connector | [ocel-etl-github](https://github.com/katsut/ocel-etl-github) | MIT |
| **CSV importer (this repo)** | ocel-etl-csv | MIT |
| Log transformation | [ocel-transform](https://github.com/katsut/ocel-transform) (crates.io: [`ocel-transform`](https://crates.io/crates/ocel-transform)) | MIT |
| Analysis library | [ocel-mine](https://github.com/katsut/ocel-mine) (crates.io: [`ocel-mine`](https://crates.io/crates/ocel-mine)) | MIT |
| Studio — UI + data sources | [ocel-studio](https://github.com/katsut/ocel-studio) | ELv2 |

## License

MIT
