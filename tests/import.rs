use ocel::AttrValue;
use ocel_etl_csv::{import, Mapping};

fn mapping(json: &str) -> Mapping {
    serde_json::from_str(json).unwrap()
}

const TICKETS: &str = "\
ticket_id,action,at,assignee,priority
T-1,open,2026-01-05 09:00:00,alice,2
T-1,assign,2026-01-05 09:30:00,alice,2
T-1,resolve,2026-01-06 10:00:00,alice,2
T-2,open,2026-01-05 11:00:00,,1
";

const TICKET_MAPPING: &str = r#"{
  "name": "tickets",
  "activity": { "column": "action" },
  "time": { "column": "at", "utcOffset": "+09:00" },
  "objects": [
    { "objectType": "ticket", "column": "ticket_id", "qualifier": "subject" },
    { "objectType": "agent", "column": "assignee", "qualifier": "actor", "prefix": "@" }
  ],
  "attributes": ["priority"]
}"#;

#[test]
fn rows_become_events_with_objects_and_typed_attributes() {
    let (log, report) = import(&mapping(TICKET_MAPPING), TICKETS).unwrap();
    assert_eq!(log.validate(), Ok(()));
    assert_eq!(report.rows, 4);
    assert_eq!(log.events.len(), 4);
    // objects: T-1, T-2, @alice
    assert_eq!(log.objects.len(), 3);

    let open = &log.events[0];
    assert_eq!(open.event_type, "open");
    // +09:00 local 09:00 == 00:00 UTC
    assert_eq!(open.time.to_rfc3339(), "2026-01-05T00:00:00+00:00");
    assert_eq!(open.attributes[0].value, AttrValue::Integer(2));
    assert!(open
        .relationships
        .iter()
        .any(|r| r.object_id == "@alice" && r.qualifier == "actor"));

    // the empty assignee cell skipped the link, honestly counted
    assert_eq!(report.skipped_links.get("agent (assignee)"), Some(&1));
    let t2 = log.events.iter().find(|e| e.id == "row:5").unwrap();
    assert_eq!(t2.relationships.len(), 1);
}

#[test]
fn fixed_activity_and_rfc3339_autodetect() {
    let csv = "id,when\nA-1,2026-03-01T12:00:00+09:00\n";
    let map = mapping(
        r#"{
          "name": "fixed",
          "activity": { "value": "observed" },
          "time": { "column": "when" },
          "objects": [ { "objectType": "thing", "column": "id", "qualifier": "subject" } ]
        }"#,
    );
    let (log, _) = import(&map, csv).unwrap();
    assert_eq!(log.events[0].event_type, "observed");
    assert_eq!(log.events[0].time.to_rfc3339(), "2026-03-01T03:00:00+00:00");
}

#[test]
fn explicit_format_and_event_id_column() {
    let csv = "eid,task,done_on\ne-9,review,05.01.2026\n";
    let map = mapping(
        r#"{
          "name": "custom",
          "activity": { "value": "done" },
          "time": { "column": "done_on", "format": "%d.%m.%Y" },
          "objects": [ { "objectType": "task", "column": "task", "qualifier": "subject" } ],
          "eventId": "eid"
        }"#,
    );
    let (log, _) = import(&map, csv).unwrap();
    assert_eq!(log.events[0].id, "e-9");
    assert_eq!(log.events[0].time.to_rfc3339(), "2026-01-05T00:00:00+00:00");
}

#[test]
fn missing_column_fails_loudly() {
    let map = mapping(TICKET_MAPPING);
    let err = import(&map, "a,b\n1,2\n").unwrap_err();
    assert!(
        err.to_string().contains("not found in the CSV header"),
        "{err}"
    );
}

#[test]
fn unparseable_time_names_the_row() {
    let csv = "ticket_id,action,at,assignee,priority\nT-1,open,someday,alice,1\n";
    let err = import(&mapping(TICKET_MAPPING), csv).unwrap_err();
    let message = err.to_string();
    assert!(message.contains("row 2"), "{message}");
    assert!(message.contains("someday"), "{message}");
}

#[test]
fn bom_in_the_header_is_tolerated() {
    let csv = "\u{feff}ticket_id,action,at,assignee,priority\nT-1,open,2026-01-05,alice,1\n";
    let (log, _) = import(&mapping(TICKET_MAPPING), csv).unwrap();
    assert_eq!(log.events.len(), 1);
}
