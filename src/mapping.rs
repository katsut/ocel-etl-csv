//! The column mapping: how one CSV row becomes one OCEL event.
//!
//! ```json
//! {
//!   "name": "support-tickets",
//!   "activity": { "column": "action" },
//!   "time": { "column": "created_at", "utcOffset": "+09:00" },
//!   "objects": [
//!     { "objectType": "ticket", "column": "ticket_id", "qualifier": "subject" },
//!     { "objectType": "agent", "column": "assignee", "qualifier": "actor", "prefix": "@" }
//!   ],
//!   "attributes": ["priority", "channel"]
//! }
//! ```

use serde::{Deserialize, Serialize};

/// A declarative "one row = one event" mapping.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Mapping {
    pub name: String,
    /// The event type: a fixed value, or taken from a column.
    pub activity: ValueOrColumn,
    /// Where the event time comes from and how to parse it.
    pub time: TimeSpec,
    /// The objects each event links to. Empty cells skip the link.
    pub objects: Vec<ObjectColumn>,
    /// Columns copied onto the event as attributes (integers and floats are
    /// typed when every value parses; anything else stays text).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attributes: Vec<String>,
    /// Column holding a stable event id; row numbers otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event_id: Option<String>,
}

/// A fixed value or a column reference.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ValueOrColumn {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub column: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
}

/// Event-time parsing: RFC 3339 and common date-time spellings are detected
/// automatically; `format` (a chrono pattern) overrides. Naive times are
/// interpreted at `utc_offset` (e.g. `+09:00`), UTC when absent.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TimeSpec {
    pub column: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub utc_offset: Option<String>,
}

/// One E2O link per row: the object's id comes from a column (with an
/// optional prefix to namespace ids, e.g. `@` for users).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ObjectColumn {
    pub object_type: String,
    pub column: String,
    pub qualifier: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prefix: Option<String>,
}
