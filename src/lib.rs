//! Freshdesk API client, query builders, and reporting utilities.
/// Authentication methods and session management.
pub mod auth;
/// HTTP client for Freshdesk API operations.
pub mod client;
/// Parsing of Freshdesk SLA durations.
pub mod duration;
/// Error types returned by the client.
pub mod error;
/// Freshdesk API response models.
pub mod models;
/// Builders and parameters for ticket queries.
pub mod query;
/// Quarterly ticket reporting and spreadsheet export.
pub mod report;

// Re-exports
pub use auth::AuthMethod;
pub use client::{FreshdeskClient, FreshdeskClientBuilder};
pub use error::{FreshdeskError, Result};
pub use models::*;
pub use query::*;
pub use report::{ProductQuarterReport, Quarter, QuarterlyReportData};
