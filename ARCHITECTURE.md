# Architecture

How the CSV importer turns spreadsheet exports into OCEL.

## One row, one event, declared columns

The mapping file — not code — says which column is the activity, which is
the timestamp, which columns name objects (with their type and id prefix),
and which become typed attributes. That makes an import reviewable and
re-runnable like a recipe, and porting a new tool's export means writing a
JSON file, not a connector.

## Honest about what a cell didn't say

Empty object cells skip the E2O link and are counted per column in the
report. Attribute values are typed (integers and floats detected, the rest
strings) so downstream filters compare numbers as numbers.

## Encodings and timestamps from the real world

UTF-8 with BOM tolerance and Shift_JIS (`--encoding sjis`) cover the exports
Japanese business tools actually produce. Timestamps accept RFC3339, a set
of common formats, or an explicit chrono format string, with a `utcOffset`
for naive local times.

## The same gate as every connector

Rows accumulate in ocel-etl's `StagingLog` and leave through `into_ocel()` —
a bad mapping fails validation at import time instead of corrupting analysis
later. Output goes through the standard connector contract (NDJSON
progress), so the studio treats a CSV import like any other source.
