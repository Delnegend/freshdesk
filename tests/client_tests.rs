//! Integration tests for ticket models, query builders and reporting helpers.

use freshdesk::models::{SearchResult, Ticket};
use freshdesk::query::{
    GetTicketInclude, GetTicketQuery, ListInclude, ListTicketsQuery, OrderBy, OrderType,
    PredefinedFilter, SearchTicketsQuery,
};
use freshdesk::report::Quarter;

/// Deserializes a ticket and resolves its named fields.
#[test]
fn test_ticket_deserialization() {
    let json_data = r#"{
        "id": 12345,
        "subject": "Test ticket subject",
        "status": 2,
        "priority": 3,
        "type": "Incident",
        "description_text": "Plain text description",
        "requester_id": 9999,
        "tags": ["network", "urgent"]
    }"#;

    let ticket: Ticket = serde_json::from_str(json_data).expect("Failed to deserialize ticket");
    assert_eq!(ticket.id, 12345);
    assert_eq!(ticket.subject, "Test ticket subject");
    assert_eq!(ticket.status, 2);
    assert_eq!(ticket.status_name(), "Open");
    assert_eq!(ticket.priority, 3);
    assert_eq!(ticket.priority_name(), "High");
    assert_eq!(ticket.ticket_type.as_deref(), Some("Incident"));
    assert_eq!(
        ticket.description_text.as_deref(),
        Some("Plain text description")
    );
    assert_eq!(ticket.tags.as_ref().unwrap().len(), 2);
}

/// Preserves timestamp offsets through serialization and list filtering.
#[test]
fn ticket_timestamps_round_trip_and_filter() {
    let ticket: Ticket = serde_json::from_value(serde_json::json!({
        "id": 1, "subject": "test", "status": 2, "priority": 1,
        "created_at": "2026-01-02T03:04:05+02:00",
        "due_by": "2026-01-03T00:00:00Z"
    }))
    .unwrap();
    let created = ticket.created_at.unwrap();
    assert_eq!(created.unix_timestamp(), 1_767_315_845);
    let serialized = serde_json::to_value(&ticket).unwrap();
    let restored: Ticket = serde_json::from_value(serialized).unwrap();
    assert_eq!(restored.created_at, ticket.created_at);
    let query = ListTicketsQuery {
        updated_since: Some(created),
        ..Default::default()
    };
    assert_eq!(
        query.to_query_pairs().unwrap()[0].1,
        "2026-01-02T03:04:05+02:00"
    );
}

/// Rejects list-filter timestamps that cannot be represented as RFC 3339.
#[test]
fn list_query_rejects_non_rfc3339_timestamp() {
    let query = ListTicketsQuery {
        updated_since: Some(time::macros::datetime!(-0001-01-01 00:00 UTC)),
        ..Default::default()
    };
    assert!(query.to_query_pairs().is_err());
}

/// Maps ticket status, priority and source codes to labels.
#[test]
fn test_ticket_status_and_priority_names() {
    let make_ticket = |status: i32, priority: i32, source: Option<i32>| Ticket {
        id: 1,
        subject: "test".to_string(),
        status,
        priority,
        description_text: None,
        description: None,
        ticket_type: None,
        requester_id: None,
        responder_id: None,
        group_id: None,
        company_id: None,
        product_id: None,
        email_config_id: None,
        created_at: None,
        updated_at: None,
        due_by: None,
        fr_due_by: None,
        is_escalated: None,
        fr_escalated: None,
        spam: None,
        source,
        association_type: None,
        tags: None,
        cc_emails: None,
        to_emails: None,
        reply_cc_emails: None,
        ticket_cc_emails: None,
        ticket_bcc_emails: None,
        custom_fields: None,
        requester: None,
        conversations: None,
        stats: None,
        company: None,
    };

    let t1 = make_ticket(2, 1, Some(1));
    assert_eq!(t1.status_name(), "Open");
    assert_eq!(t1.priority_name(), "Low");
    assert_eq!(t1.source_name(), "Email");

    let t2 = make_ticket(4, 4, Some(3));
    assert_eq!(t2.status_name(), "Resolved");
    assert_eq!(t2.priority_name(), "Urgent");
    assert_eq!(t2.source_name(), "Phone");

    let t3 = make_ticket(7, 2, Some(4));
    assert_eq!(t3.status_name(), "Waiting on Third Party");
    assert_eq!(t3.priority_name(), "Medium");
    assert_eq!(t3.source_name(), "Chat");
}

/// Serializes list filters, sorting, pagination and includes.
#[test]
fn test_list_tickets_query_builder() {
    let query = ListTicketsQuery::new()
        .filter(PredefinedFilter::NewAndMyOpen)
        .page(2)
        .per_page(50)
        .order_by(OrderBy::CreatedAt)
        .order_type(OrderType::Desc)
        .include(&[ListInclude::Description, ListInclude::Requester]);

    let pairs = query.to_query_pairs().unwrap();
    let map: std::collections::HashMap<_, _> = pairs.into_iter().collect();

    assert_eq!(
        map.get("filter").map(String::as_str),
        Some("new_and_my_open")
    );
    assert_eq!(map.get("page").map(String::as_str), Some("2"));
    assert_eq!(map.get("per_page").map(String::as_str), Some("50"));
    assert_eq!(map.get("order_by").map(String::as_str), Some("created_at"));
    assert_eq!(map.get("order_type").map(String::as_str), Some("desc"));
    assert_eq!(
        map.get("include").map(String::as_str),
        Some("description,requester")
    );
}

/// Serializes a search expression and page number.
#[test]
fn test_search_tickets_query() {
    let query = SearchTicketsQuery::new("status:2 AND priority:1").page(3);
    let pairs = query.to_query_pairs();
    let map: std::collections::HashMap<_, _> = pairs.into_iter().collect();

    assert_eq!(
        map.get("query").map(String::as_str),
        Some("\"status:2 AND priority:1\"")
    );
    assert_eq!(map.get("page").map(String::as_str), Some("3"));
}

/// Combines search-builder filters into the expected expression.
#[test]
fn test_ticket_search_builder() {
    let query = SearchTicketsQuery::builder()
        .component("your-product")
        .created_after("2026-09-01")
        .created_before("2026-09-30")
        .status(2)
        .priority(1)
        .page(2)
        .build();

    assert_eq!(
        query.query,
        "cf__components:'your-product' AND created_at:>'2026-09-01' AND created_at:<'2026-09-30' AND status:2 AND priority:1"
    );
    assert_eq!(query.page, Some(2));
}

/// Serializes included resources for a single-ticket query.
#[test]
fn test_get_ticket_query() {
    let query =
        GetTicketQuery::new().include(&[GetTicketInclude::Conversations, GetTicketInclude::Stats]);
    let pairs = query.to_query_pairs();
    let map: std::collections::HashMap<_, _> = pairs.into_iter().collect();

    assert_eq!(
        map.get("include").map(String::as_str),
        Some("conversations,stats")
    );
}

/// Deserializes a search response containing tickets.
#[test]
fn test_search_result_deserialization() {
    let json_data = r#"{
        "total": 1,
        "results": [
            {
                "id": 999,
                "subject": "Searched ticket",
                "status": 2,
                "priority": 1
            }
        ]
    }"#;

    let res: SearchResult<Ticket> =
        serde_json::from_str(json_data).expect("Failed to deserialize search result");
    assert_eq!(res.total, 1);
    assert_eq!(res.results.len(), 1);
    assert_eq!(res.results[0].id, 999);
}

/// Parses and matches the configured product set case-insensitively.
#[test]
fn test_default_in_charge_products() {
    use freshdesk::report::{is_in_product_set, parse_product_set};

    // Exercises the pure parser with arbitrary placeholder names, so this test
    // stays tenant-agnostic and needs no process-wide env mutation.
    let set = parse_product_set("alpha,beta,Gamma").expect("should parse a non-empty list");
    assert_eq!(set.len(), 3, "should parse 3 products: {set:?}");

    for prod in ["alpha", "beta", "Gamma"] {
        assert!(
            is_in_product_set(prod, &set),
            "Expected {prod} to be in the in-charge set"
        );
        assert!(
            is_in_product_set(&prod.to_lowercase(), &set),
            "Lookup should be case insensitive for {prod}"
        );
    }

    for prod in ["delta", "epsilon", "not-present"] {
        assert!(
            !is_in_product_set(prod, &set),
            "Expected {prod} to be absent from the in-charge set"
        );
    }

    // Surrounding whitespace is trimmed.
    assert!(is_in_product_set("  alpha  ", &set));
    // Multi-word names survive intact.
    let multi = parse_product_set("Multi Word,other").expect("should parse");
    assert!(multi.contains("multi word"));

    // Empty / separator-only input yields None.
    assert!(parse_product_set("").is_none());
    assert!(parse_product_set(" , , ").is_none());
}

/// Builds a minimal ticket carrying only the fields the overdue logic reads.
fn ticket_with_overdue_fields(
    ttr_overdue: Option<&str>,
    l3_allowed: Option<&str>,
    l3_actual: Option<&str>,
) -> Ticket {
    let mut custom_fields = std::collections::HashMap::new();
    if let Some(v) = ttr_overdue {
        custom_fields.insert("cf_ttr_overdue".to_string(), serde_json::json!(v));
    }
    if let Some(v) = l3_allowed {
        custom_fields.insert("cf__l3_time_allowed".to_string(), serde_json::json!(v));
    }
    if let Some(v) = l3_actual {
        custom_fields.insert("cf__l3_time_actual".to_string(), serde_json::json!(v));
    }
    let json = serde_json::json!({
        "id": 1,
        "subject": "test",
        "status": 2,
        "priority": 1,
        "custom_fields": custom_fields,
    });
    serde_json::from_value(json).expect("ticket fixture should deserialize")
}

/// Extracts L3 durations from ticket custom fields.
#[test]
fn test_l3_duration_extraction() {
    let t = ticket_with_overdue_fields(Some("Yes"), Some("2d 18h"), Some("10m 54s"));
    assert_eq!(t.l3_time_allowed(), Some(2 * 86_400 + 18 * 3_600));
    assert_eq!(t.l3_time_actual(), Some(10 * 60 + 54));
}

/// Uses a strict comparison to determine L3 violations.
#[test]
fn test_l3_violation_compares_actual_against_allowed() {
    // actual > allowed => violated
    assert!(ticket_with_overdue_fields(Some("Yes"), Some("3h"), Some("4h 1m")).l3_time_violated());
    // actual == allowed => not violated (strict comparison)
    assert!(!ticket_with_overdue_fields(Some("Yes"), Some("3h"), Some("3h")).l3_time_violated());
    // actual < allowed => not violated
    assert!(
        !ticket_with_overdue_fields(Some("Yes"), Some("3h"), Some("2h 59m")).l3_time_violated()
    );
}

/// Requires both L3 durations before reporting a violation.
#[test]
fn test_l3_violation_requires_both_values() {
    // Missing either side cannot prove a violation.
    assert!(!ticket_with_overdue_fields(Some("Yes"), Some("3h"), None).l3_time_violated());
    assert!(!ticket_with_overdue_fields(Some("Yes"), None, Some("4h")).l3_time_violated());
    assert!(!ticket_with_overdue_fields(Some("Yes"), None, None).l3_time_violated());
    // 0s on both sides is a legitimate "not violated".
    assert!(!ticket_with_overdue_fields(Some("Yes"), Some("0s"), Some("0s")).l3_time_violated());
}

/// Requires both TTR and L3 breaches for an overdue ticket.
#[test]
fn test_overdue_requires_ttr_and_l3() {
    // Both breached => overdue.
    assert!(ticket_with_overdue_fields(Some("Yes"), Some("3h"), Some("4h")).ttr_overdue());
    // TTR breached but L3 within SLA => NOT overdue (the AND criterion).
    assert!(!ticket_with_overdue_fields(Some("Yes"), Some("3h"), Some("1h")).ttr_overdue());
    // L3 breached but TTR within SLA => NOT overdue.
    assert!(!ticket_with_overdue_fields(Some("No"), Some("3h"), Some("4h")).ttr_overdue());
    // Neither breached => not overdue.
    assert!(!ticket_with_overdue_fields(Some("No"), Some("3h"), Some("1h")).ttr_overdue());
    // TTR breached, L3 data absent => NOT overdue (criterion unmet).
    assert!(!ticket_with_overdue_fields(Some("Yes"), None, None).ttr_overdue());
}

/// Writes workbook checkboxes and overdue-rate formulas.
#[test]
fn test_excel_checkbox_and_formula_writer() {
    use rust_xlsxwriter::{Format, Workbook};

    let mut workbook = Workbook::new();
    let worksheet = workbook.add_worksheet();

    let percent_format = Format::new().set_num_format("0.00%");

    // Headers
    worksheet.write(0, 0, "In Charge").unwrap();
    worksheet.write(0, 1, "Product").unwrap();
    worksheet.write(0, 2, "Total Tickets").unwrap();
    worksheet.write(0, 3, "Total Overdue Ticket").unwrap();
    worksheet.write(0, 4, "Overdue Rate").unwrap();
    worksheet.write(0, 5, "Overdue Tickets").unwrap();

    // Row 1 (a product, checked in charge -> true)
    worksheet.insert_checkbox(1, 0, true).unwrap();
    worksheet.write(1, 1, "Product-A").unwrap();
    worksheet.write(1, 2, 748).unwrap();
    worksheet.write(1, 3, 64).unwrap();
    worksheet
        .write_formula_with_format(1, 4, "=IF(C2>0, D2/C2, 0)", &percent_format)
        .unwrap();
    worksheet.write(1, 5, "82348, 82279").unwrap();

    // Row 2 (another product, not in charge -> false)
    worksheet.insert_checkbox(2, 0, false).unwrap();
    worksheet.write(2, 1, "Product-B").unwrap();
    worksheet.write(2, 2, 670).unwrap();
    worksheet.write(2, 3, 10).unwrap();
    worksheet
        .write_formula_with_format(2, 4, "=IF(C3>0, D3/C3, 0)", &percent_format)
        .unwrap();
    worksheet.write(2, 5, "78194, 77422").unwrap();

    // Overdue Rate summary on the right (Col H = 7, Col I = 8)
    worksheet.write(0, 7, "Overdue Rate").unwrap();
    worksheet
        .write_formula_with_format(
            0,
            8,
            "=IF(SUMIF(A2:A3, TRUE, C2:C3)>0, SUMIF(A2:A3, TRUE, D2:D3)/SUMIF(A2:A3, TRUE, C2:C3), 0)",
            &percent_format,
        )
        .unwrap();

    let buf = workbook.save_to_buffer().unwrap();
    assert_ne!(buf, Vec::<u8>::new());
}

/// Parses quarter identifiers and computes exclusive search bounds.
#[test]
fn test_quarter_parsing_and_date_bounds() {
    let q1 = Quarter::parse("2026Q1").unwrap();
    assert_eq!(q1.year, 2026);
    assert_eq!(q1.quarter, 1);
    let (_, _, s1, e1) = q1.search_date_bounds().unwrap();
    assert_eq!(s1, "2025-12-31");
    assert_eq!(e1, "2026-04-01");

    let q3 = Quarter::parse("2026-Q3").unwrap();
    assert_eq!(q3.year, 2026);
    assert_eq!(q3.quarter, 3);
    let (_, _, s3, e3) = q3.search_date_bounds().unwrap();
    assert_eq!(s3, "2026-06-30");
    assert_eq!(e3, "2026-10-01");
    assert_eq!(q3.to_string_code(), "2026Q3");

    assert!(Quarter::parse("invalid").is_err());
    assert!(Quarter::parse("2026Q5").is_err());
    assert!(
        Quarter {
            year: 2026,
            quarter: 0
        }
        .search_date_bounds()
        .is_err()
    );
}
