//! Applying a mapping to CSV bytes: rows in, a valid OCEL log out.

use std::collections::BTreeMap;

use chrono::{DateTime, FixedOffset, NaiveDate, NaiveDateTime, Utc};
use ocel::{AttrValue, Ocel, Violation};
use ocel_etl::{StagingEvent, StagingLog};
use thiserror::Error;

use crate::mapping::Mapping;

#[derive(Debug, Error)]
pub enum ImportError {
    #[error("mapping: activity needs either `column` or `value`")]
    ActivityUnspecified,

    #[error("mapping: invalid utcOffset {0:?} (expected e.g. +09:00)")]
    BadOffset(String),

    #[error("csv: {0}")]
    Csv(#[from] csv::Error),

    #[error("column {column:?} not found in the CSV header")]
    MissingColumn { column: String },

    #[error("row {row}: cannot parse time {value:?}{hint}")]
    BadTime {
        row: usize,
        value: String,
        hint: String,
    },

    #[error("row {row}: empty {what}")]
    EmptyField { row: usize, what: String },

    #[error("the imported data is not a valid OCEL log: {0:?}")]
    Invalid(Vec<Violation>),
}

/// What an import did, for honest reporting.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportReport {
    pub rows: usize,
    pub events: usize,
    pub objects: usize,
    /// Rows whose object cells were empty, per (object type, column).
    pub skipped_links: BTreeMap<String, usize>,
}

struct Columns {
    activity: Option<usize>,
    time: usize,
    event_id: Option<usize>,
    objects: Vec<usize>,
    attributes: Vec<usize>,
}

fn column_index(headers: &csv::StringRecord, name: &str) -> Result<usize, ImportError> {
    headers
        .iter()
        .position(|h| h.trim_start_matches('\u{feff}') == name)
        .ok_or_else(|| ImportError::MissingColumn {
            column: name.to_owned(),
        })
}

fn resolve_columns(mapping: &Mapping, headers: &csv::StringRecord) -> Result<Columns, ImportError> {
    let activity = mapping
        .activity
        .column
        .as_deref()
        .map(|c| column_index(headers, c))
        .transpose()?;
    if activity.is_none() && mapping.activity.value.is_none() {
        return Err(ImportError::ActivityUnspecified);
    }
    Ok(Columns {
        activity,
        time: column_index(headers, &mapping.time.column)?,
        event_id: mapping
            .event_id
            .as_deref()
            .map(|c| column_index(headers, c))
            .transpose()?,
        objects: mapping
            .objects
            .iter()
            .map(|o| column_index(headers, &o.column))
            .collect::<Result<_, _>>()?,
        attributes: mapping
            .attributes
            .iter()
            .map(|a| column_index(headers, a))
            .collect::<Result<_, _>>()?,
    })
}

fn parse_offset(spec: Option<&str>) -> Result<FixedOffset, ImportError> {
    let Some(raw) = spec else {
        return Ok(FixedOffset::east_opt(0).expect("UTC is valid"));
    };
    let parsed: Result<FixedOffset, _> = raw.parse();
    parsed.map_err(|_| ImportError::BadOffset(raw.to_owned()))
}

/// Common spellings tried in order when no explicit format is given.
const NAIVE_FORMATS: [&str; 6] = [
    "%Y-%m-%d %H:%M:%S",
    "%Y/%m/%d %H:%M:%S",
    "%Y-%m-%d %H:%M",
    "%Y/%m/%d %H:%M",
    "%Y-%m-%d",
    "%Y/%m/%d",
];

fn parse_time(
    raw: &str,
    format: Option<&str>,
    offset: FixedOffset,
    row: usize,
) -> Result<DateTime<Utc>, ImportError> {
    let bad = |hint: &str| ImportError::BadTime {
        row,
        value: raw.to_owned(),
        hint: hint.to_owned(),
    };
    if let Some(format) = format {
        let naive = NaiveDateTime::parse_from_str(raw, format)
            .or_else(|_| NaiveDate::parse_from_str(raw, format).map(NaiveDateTime::from))
            .map_err(|e| bad(&format!(" with format {format:?}: {e}")))?;
        return resolve_naive(naive, offset, row, raw);
    }
    if let Ok(instant) = DateTime::parse_from_rfc3339(raw) {
        return Ok(instant.to_utc());
    }
    for pattern in NAIVE_FORMATS {
        if let Ok(naive) = NaiveDateTime::parse_from_str(raw, pattern) {
            return resolve_naive(naive, offset, row, raw);
        }
        if let Ok(date) = NaiveDate::parse_from_str(raw, pattern) {
            return resolve_naive(date.into(), offset, row, raw);
        }
    }
    Err(bad(
        " (RFC 3339 or a common date-time; set `format` for anything else)",
    ))
}

fn resolve_naive(
    naive: NaiveDateTime,
    offset: FixedOffset,
    row: usize,
    raw: &str,
) -> Result<DateTime<Utc>, ImportError> {
    naive
        .and_local_timezone(offset)
        .single()
        .map(|t| t.to_utc())
        .ok_or_else(|| ImportError::BadTime {
            row,
            value: raw.to_owned(),
            hint: " (ambiguous local time)".to_owned(),
        })
}

/// Integers and floats become typed values; everything else stays text.
/// (Conflicting types across rows degrade back to text at the gate.)
fn attr_value(raw: &str) -> AttrValue {
    if let Ok(i) = raw.parse::<i64>() {
        return AttrValue::Integer(i);
    }
    if let Ok(f) = raw.parse::<f64>() {
        return AttrValue::Float(f);
    }
    AttrValue::String(raw.to_owned())
}

/// Import decoded CSV text through `mapping` into a valid OCEL log.
pub fn import(mapping: &Mapping, text: &str) -> Result<(Ocel, ImportReport), ImportError> {
    let mut reader = csv::ReaderBuilder::new()
        .flexible(false)
        .from_reader(text.as_bytes());
    let headers = reader.headers()?.clone();
    let columns = resolve_columns(mapping, &headers)?;
    let offset = parse_offset(mapping.time.utc_offset.as_deref())?;

    let mut staging = StagingLog::new();
    let mut rows = 0usize;
    let mut skipped_links: BTreeMap<String, usize> = BTreeMap::new();

    for (index, record) in reader.records().enumerate() {
        let record = record?;
        let row = index + 2; // 1-based, after the header line
        rows += 1;

        let activity = match columns.activity {
            Some(col) => record.get(col).unwrap_or("").trim().to_owned(),
            None => mapping.activity.value.clone().expect("checked in resolve"),
        };
        if activity.is_empty() {
            return Err(ImportError::EmptyField {
                row,
                what: "activity".to_owned(),
            });
        }
        let time = parse_time(
            record.get(columns.time).unwrap_or("").trim(),
            mapping.time.format.as_deref(),
            offset,
            row,
        )?;
        let id = match columns.event_id {
            Some(col) => {
                let raw = record.get(col).unwrap_or("").trim();
                if raw.is_empty() {
                    return Err(ImportError::EmptyField {
                        row,
                        what: format!("event id column {:?}", mapping.event_id),
                    });
                }
                raw.to_owned()
            }
            None => format!("row:{row}"),
        };

        let mut relations = Vec::new();
        for (object, &col) in mapping.objects.iter().zip(&columns.objects) {
            let cell = record.get(col).unwrap_or("").trim();
            if cell.is_empty() {
                *skipped_links
                    .entry(format!("{} ({})", object.object_type, object.column))
                    .or_insert(0) += 1;
                continue;
            }
            let object_id = format!("{}{cell}", object.prefix.as_deref().unwrap_or(""));
            staging.upsert_object(&object_id, &object.object_type);
            relations.push((object_id, object.qualifier.clone()));
        }

        let attributes = mapping
            .attributes
            .iter()
            .zip(&columns.attributes)
            .filter_map(|(name, &col)| {
                let cell = record.get(col).unwrap_or("").trim();
                (!cell.is_empty()).then(|| (name.clone(), attr_value(cell)))
            })
            .collect();

        staging.add_event(StagingEvent {
            id,
            event_type: activity,
            time,
            attributes,
            relations,
        });
    }

    let log = staging.into_ocel().map_err(ImportError::Invalid)?;
    let report = ImportReport {
        rows,
        events: log.events.len(),
        objects: log.objects.len(),
        skipped_links,
    };
    Ok((log, report))
}
