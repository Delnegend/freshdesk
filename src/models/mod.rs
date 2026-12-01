//! Freshdesk API models and ticket-derived properties.
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use time::OffsetDateTime;

/// Represents a Freshdesk Ticket.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ticket {
    /// Unique ticket identifier.
    pub id: u64,

    /// Ticket subject line.
    pub subject: String,

    /// Numeric Freshdesk status code.
    pub status: i32,

    /// Numeric Freshdesk priority code.
    pub priority: i32,

    /// Plain-text ticket description.
    #[serde(default)]
    pub description_text: Option<String>,

    /// HTML ticket description.
    #[serde(default)]
    pub description: Option<String>,

    /// Ticket type, serialized as `type`.
    #[serde(rename = "type", default)]
    pub ticket_type: Option<String>,

    /// Identifier of the contact who requested the ticket.
    #[serde(default)]
    pub requester_id: Option<u64>,

    /// Identifier of the assigned agent.
    #[serde(default)]
    pub responder_id: Option<u64>,

    /// Identifier of the assigned group.
    #[serde(default)]
    pub group_id: Option<u64>,

    /// Identifier of the associated company.
    #[serde(default)]
    pub company_id: Option<u64>,

    /// Identifier of the associated product.
    #[serde(default)]
    pub product_id: Option<u64>,

    /// Identifier of the associated support email configuration.
    #[serde(default)]
    pub email_config_id: Option<u64>,

    /// Time the ticket was created.
    #[serde(default, with = "time::serde::rfc3339::option")]
    pub created_at: Option<OffsetDateTime>,

    /// Time the ticket was last updated.
    #[serde(default, with = "time::serde::rfc3339::option")]
    pub updated_at: Option<OffsetDateTime>,

    /// Resolution deadline.
    #[serde(default, with = "time::serde::rfc3339::option")]
    pub due_by: Option<OffsetDateTime>,

    /// First-response deadline.
    #[serde(default, with = "time::serde::rfc3339::option")]
    pub fr_due_by: Option<OffsetDateTime>,
    #[serde(default)]
    /// Whether the ticket has been escalated.
    pub is_escalated: Option<bool>,

    #[serde(default)]
    /// Whether the first response was escalated.
    pub fr_escalated: Option<bool>,

    #[serde(default)]
    /// Whether the ticket is marked as spam.
    pub spam: Option<bool>,

    #[serde(default)]
    /// Numeric code identifying the ticket's source channel.
    pub source: Option<i32>,

    #[serde(default)]
    /// Numeric code describing the ticket association.
    pub association_type: Option<i32>,

    #[serde(default)]
    /// Tags attached to the ticket.
    pub tags: Option<Vec<String>>,

    #[serde(default)]
    /// Email addresses copied on the ticket.
    pub cc_emails: Option<Vec<String>>,

    #[serde(default)]
    /// Email recipients of the ticket.
    pub to_emails: Option<Vec<String>>,

    #[serde(default)]
    /// Email addresses copied on replies.
    pub reply_cc_emails: Option<Vec<String>>,

    #[serde(default)]
    /// Email addresses copied on ticket notifications.
    pub ticket_cc_emails: Option<Vec<String>>,

    #[serde(default)]
    /// Email addresses blind-copied on ticket notifications.
    pub ticket_bcc_emails: Option<Vec<String>>,

    #[serde(default)]
    /// Custom field values keyed by their Freshdesk names.
    pub custom_fields: Option<HashMap<String, serde_json::Value>>,

    #[serde(default)]
    /// Expanded requester details, when included.
    pub requester: Option<Requester>,

    #[serde(default)]
    /// Expanded ticket conversations, when included.
    pub conversations: Option<Vec<Conversation>>,

    #[serde(default)]
    /// Expanded ticket statistics, when included.
    pub stats: Option<TicketStats>,

    #[serde(default)]
    /// Expanded company details, when included.
    pub company: Option<Company>,
}

impl Ticket {
    /// Human-readable ticket status.
    #[must_use]
    pub const fn status_name(&self) -> &'static str {
        match self.status {
            2 => "Open",
            3 => "Pending",
            4 => "Resolved",
            5 => "Closed",
            6 => "Waiting on Customer",
            7 => "Waiting on Third Party",
            _ => "Custom/Unknown",
        }
    }

    /// Human-readable ticket priority.
    #[must_use]
    pub const fn priority_name(&self) -> &'static str {
        match self.priority {
            1 => "Low",
            2 => "Medium",
            3 => "High",
            4 => "Urgent",
            _ => "Unknown",
        }
    }

    /// Human-readable ticket source.
    #[must_use]
    pub const fn source_name(&self) -> &'static str {
        match self.source {
            Some(1) => "Email",
            Some(2) => "Portal",
            Some(3) => "Phone",
            Some(4) => "Chat",
            Some(5) => "Feedback Widget",
            Some(6) => "Outbound Email",
            Some(7) => "E-commerce",
            Some(8) => "Bot",
            Some(9) => "Whatsapp",
            Some(10) => "Apple Messages",
            _ => "Other",
        }
    }

    /// Date of creation of the ticket (`created_at`).
    #[must_use]
    pub const fn created_at(&self) -> Option<OffsetDateTime> {
        self.created_at
    }

    /// TTR Time (Resolution Due Date).
    /// Corresponds to the target resolution deadline (`due_by`).
    #[must_use]
    pub const fn ttr_time(&self) -> Option<OffsetDateTime> {
        self.due_by
    }

    /// TTR remaining/elapsed time duration string from `cf_ttr_time` (e.g. "6d 23h 44m 36s" or "-2d 10h 57m").
    #[must_use]
    pub fn ttr_time_str(&self) -> Option<&str> {
        self.custom_field_str("cf_ttr_time")
    }

    /// `_L3 Time Allowed` (`cf__l3_time_allowed`) in seconds, e.g. `"2d 18h"`.
    pub fn l3_time_allowed(&self) -> Option<i64> {
        self.custom_field_str("cf__l3_time_allowed")
            .and_then(crate::duration::parse_duration)
    }

    /// `_L3 Time Actual` (`cf__l3_time_actual`) in seconds, e.g. `"10m 54s"`.
    pub fn l3_time_actual(&self) -> Option<i64> {
        self.custom_field_str("cf__l3_time_actual")
            .and_then(crate::duration::parse_duration)
    }

    /// True when the L3 escalation SLA was breached, i.e. `_L3 Time Actual`
    /// is strictly greater than `_L3 Time Allowed`.
    ///
    /// Both values must be present and parseable; a ticket with no L3 data is
    /// never treated as L3-violated. This is derived from the raw time fields
    /// rather than read from the upstream `cf__l3_violated` automation field,
    /// so it stays correct even if that automation goes stale.
    #[must_use]
    pub fn l3_time_violated(&self) -> bool {
        match (self.l3_time_actual(), self.l3_time_allowed()) {
            (Some(actual), Some(allowed)) => actual > allowed,
            _ => false,
        }
    }

    /// Overdue: the ticket has breached its resolution SLA **and** its L3
    /// escalation SLA (`_L3 Time Actual` > `_L3 Time Allowed`).
    ///
    /// A ticket must satisfy both criteria to be reported as overdue.
    #[must_use]
    pub fn ttr_overdue(&self) -> bool {
        self.ttr_overdue_base() && self.l3_time_violated()
    }

    /// Whether the ticket breached its TTR SLA, ignoring the L3 criterion.
    ///
    /// Reads `cf_ttr_overdue` ("Yes"/"No"), falling back to comparing `due_by`
    /// against the current time for tickets that are not yet resolved or closed.
    fn ttr_overdue_base(&self) -> bool {
        if let Some(val) = self.custom_field_str("cf_ttr_overdue") {
            if val.eq_ignore_ascii_case("yes") || val.eq_ignore_ascii_case("true") || val == "1" {
                return true;
            }
            if val.eq_ignore_ascii_case("no") || val.eq_ignore_ascii_case("false") || val == "0" {
                return false;
            }
        }
        if let Some(due) = self.due_by
            && self.status != 4
            && self.status != 5
        {
            return due < OffsetDateTime::now_utc();
        }
        false
    }

    /// Components (list of products): extracts the component(s) assigned to this ticket.
    /// Inspects `cf__components` and fallbacks to `cf_component`.
    #[must_use]
    pub fn components(&self) -> Vec<String> {
        if let Some(cf) = &self.custom_fields {
            if let Some(val) = cf.get("cf__components") {
                if let Some(s) = val.as_str() {
                    let trimmed = s.trim();
                    if !trimmed.is_empty() && trimmed != "null" {
                        return vec![trimmed.to_string()];
                    }
                } else if let Some(arr) = val.as_array() {
                    let items: Vec<String> = arr
                        .iter()
                        .filter_map(|v| v.as_str().map(|s| s.trim().to_string()))
                        .filter(|s| !s.is_empty() && s != "null")
                        .collect();
                    if !items.is_empty() {
                        return items;
                    }
                }
            }
            if let Some(val) = cf.get("cf_component")
                && let Some(s) = val.as_str()
            {
                let trimmed = s.trim();
                if !trimmed.is_empty() && trimmed != "null" {
                    return vec![trimmed.to_string()];
                }
            }
        }
        Vec::new()
    }

    /// Primary component for this ticket, if any.
    #[must_use]
    pub fn primary_component(&self) -> Option<String> {
        self.components().into_iter().next()
    }

    /// Retrieve a custom field value as a string slice by key.
    #[must_use]
    pub fn custom_field_str(&self, key: &str) -> Option<&str> {
        self.custom_fields.as_ref()?.get(key)?.as_str()
    }

    /// Extracts the specific requested properties:
    /// - TTR Time (datetime)
    /// - TTR Overdue (boolean)
    /// - _Components (list of products)
    /// - Date creation (datetime)
    #[must_use]
    pub fn summary_properties(&self) -> TicketSummaryProperties {
        TicketSummaryProperties {
            id: self.id,
            subject: self.subject.clone(),
            created_at: self.created_at,
            ttr_time: self.ttr_time(),
            ttr_time_str: self.ttr_time_str().map(str::to_string),
            ttr_overdue: self.ttr_overdue(),
            components: self.components(),
        }
    }
}

/// Extracted summary properties for a ticket.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TicketSummaryProperties {
    /// Unique ticket identifier.
    pub id: u64,
    /// Ticket subject line.
    pub subject: String,
    /// Ticket creation time.
    #[serde(default, with = "time::serde::rfc3339::option")]
    pub created_at: Option<OffsetDateTime>,
    /// Target resolution deadline.
    #[serde(default, with = "time::serde::rfc3339::option")]
    pub ttr_time: Option<OffsetDateTime>,
    /// Remaining or elapsed TTR duration as supplied by Freshdesk.
    pub ttr_time_str: Option<String>,
    /// Whether both the resolution and L3 escalation SLAs were breached.
    pub ttr_overdue: bool,
    /// Components assigned to the ticket.
    pub components: Vec<String>,
}
/// Represents the requester of a Ticket.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Requester {
    /// Requester contact identifier.
    #[serde(default)]
    pub id: Option<u64>,

    /// Requester's name.
    #[serde(default)]
    pub name: Option<String>,

    /// Requester's email address.
    #[serde(default)]
    pub email: Option<String>,

    /// Requester's phone number.
    #[serde(default)]
    pub phone: Option<String>,

    /// Requester's mobile number.
    #[serde(default)]
    pub mobile: Option<String>,
}

/// Represents a conversation/note on a Ticket.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Conversation {
    /// Unique conversation identifier.
    pub id: u64,

    /// HTML conversation body.
    #[serde(default)]
    pub body: Option<String>,

    /// Plain-text conversation body.
    #[serde(default)]
    pub body_text: Option<String>,

    /// Whether the conversation was received from outside support.
    #[serde(default)]
    pub incoming: Option<bool>,

    /// Whether the note is private to agents.
    #[serde(default)]
    pub private: Option<bool>,

    /// Identifier of the user who created the conversation.
    #[serde(default)]
    pub user_id: Option<u64>,

    /// Support email address associated with the conversation.
    #[serde(default)]
    pub support_email: Option<String>,

    /// Sender email address.
    #[serde(default)]
    pub from_email: Option<String>,

    /// Recipient email addresses.
    #[serde(default)]
    pub to_emails: Option<Vec<String>>,

    /// Email addresses copied on the conversation.
    #[serde(default)]
    pub cc_emails: Option<Vec<String>>,

    /// Email addresses blind-copied on the conversation.
    #[serde(default)]
    pub bcc_emails: Option<Vec<String>>,

    /// Time the conversation was created.
    #[serde(default, with = "time::serde::rfc3339::option")]
    pub created_at: Option<OffsetDateTime>,

    /// Time the conversation was last updated.
    #[serde(default, with = "time::serde::rfc3339::option")]
    pub updated_at: Option<OffsetDateTime>,
}

/// Represents Ticket statistics.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TicketStats {
    /// Time an agent last responded.
    #[serde(default, with = "time::serde::rfc3339::option")]
    pub agent_responded_at: Option<OffsetDateTime>,

    /// Time the requester last responded.
    #[serde(default, with = "time::serde::rfc3339::option")]
    pub requester_responded_at: Option<OffsetDateTime>,

    /// Time of the first agent response.
    #[serde(default, with = "time::serde::rfc3339::option")]
    pub first_responded_at: Option<OffsetDateTime>,

    /// Time the ticket status was last updated.
    #[serde(default, with = "time::serde::rfc3339::option")]
    pub status_updated_at: Option<OffsetDateTime>,

    /// Time the ticket was reopened.
    #[serde(default, with = "time::serde::rfc3339::option")]
    pub reopened_at: Option<OffsetDateTime>,

    /// Time the ticket was resolved.
    #[serde(default, with = "time::serde::rfc3339::option")]
    pub resolved_at: Option<OffsetDateTime>,

    /// Time the ticket was closed.
    #[serde(default, with = "time::serde::rfc3339::option")]
    pub closed_at: Option<OffsetDateTime>,

    /// Time the ticket entered its pending state.
    #[serde(default, with = "time::serde::rfc3339::option")]
    pub pending_since: Option<OffsetDateTime>,
}

/// Represents a company.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Company {
    /// Unique company identifier.
    pub id: u64,

    /// Company name.
    #[serde(default)]
    pub name: Option<String>,

    /// Company description.
    #[serde(default)]
    pub description: Option<String>,
}

/// Container for search results.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResult<T> {
    /// Total number of matching results.
    pub total: usize,
    /// Results returned in this response.
    pub results: Vec<T>,
}

/// Represents an Agent.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Agent {
    /// Unique agent identifier.
    pub id: u64,

    /// Whether the agent is available.
    #[serde(default)]
    pub available: Option<bool>,

    /// Whether the agent is an occasional agent.
    #[serde(default)]
    pub occasional: Option<bool>,

    /// Agent's signature.
    #[serde(default)]
    pub signature: Option<String>,

    /// Numeric code describing the agent's ticket access scope.
    #[serde(default)]
    pub ticket_scope: Option<i32>,

    /// Identifiers of groups the agent belongs to.
    #[serde(default)]
    pub group_ids: Option<Vec<u64>>,

    /// Identifiers of roles assigned to the agent.
    #[serde(default)]
    pub role_ids: Option<Vec<u64>>,

    /// Agent's contact details.
    #[serde(default)]
    pub contact: Option<AgentContact>,
}

/// Contact details embedded in an Agent.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentContact {
    /// Whether the contact is active.
    #[serde(default)]
    pub active: Option<bool>,

    /// Agent's name.
    #[serde(default)]
    pub name: Option<String>,

    /// Agent's email address.
    #[serde(default)]
    pub email: Option<String>,

    /// Agent's job title.
    #[serde(default)]
    pub job_title: Option<String>,

    /// Agent's preferred language.
    #[serde(default)]
    pub language: Option<String>,

    /// Agent's phone number.
    #[serde(default)]
    pub phone: Option<String>,

    /// Agent's mobile number.
    #[serde(default)]
    pub mobile: Option<String>,

    /// Agent's time zone.
    #[serde(default)]
    pub time_zone: Option<String>,
}

/// Field definition from `GET /api/v2/ticket_fields`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TicketField {
    /// Unique field identifier.
    pub id: u64,
    /// Internal field name.
    pub name: String,
    /// Display label for the field.
    pub label: String,

    /// Field type, serialized as `type`.
    #[serde(rename = "type")]
    pub field_type: String,

    /// Description of the field.
    #[serde(default)]
    pub description: Option<String>,

    /// Available choices in the API's array or object representation.
    #[serde(default)]
    pub choices: Option<serde_json::Value>,
}

impl TicketField {
    /// Extracts choices as a list of strings regardless of whether choices
    /// is an array (e.g. `["choice1", "choice2"]`) or an object map.
    #[must_use]
    pub fn choices_list(&self) -> Vec<String> {
        let mut list = Vec::new();
        if let Some(choices) = &self.choices {
            if let Some(arr) = choices.as_array() {
                for v in arr {
                    if let Some(s) = v.as_str() {
                        list.push(s.to_string());
                    }
                }
            } else if let Some(obj) = choices.as_object() {
                for key in obj.keys() {
                    list.push(key.clone());
                }
            }
        }
        list
    }
}
