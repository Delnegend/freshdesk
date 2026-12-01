use rust_xlsxwriter::{Color, Format, FormatAlign, FormatBorder, Workbook};
use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::path::Path;
use tracing::info;

use crate::client::FreshdeskClient;
use crate::error::{FreshdeskError, Result};

/// Represents a calendar quarter (e.g. 2026Q3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Quarter {
    /// Calendar year of the quarter.
    pub year: i32,
    /// Quarter number from 1 through 4.
    pub quarter: u8,
}

impl Quarter {
    /// Parse string like "2026Q3", "2026-Q3", "2026q3".
    ///
    /// # Errors
    /// Returns a configuration error if the quarter is malformed or out of range.
    pub fn parse(s: &str) -> Result<Self> {
        let trimmed = s.trim().to_uppercase();
        let cleaned = trimmed.replace('-', "");

        let Some((year, quarter)) = cleaned.split_once('Q') else {
            return Err(FreshdeskError::Configuration(format!(
                "Invalid quarter format: '{s}'. Expected format like '2026Q3'"
            )));
        };
        if quarter.contains('Q') {
            return Err(FreshdeskError::Configuration(format!(
                "Invalid quarter format: '{s}'. Expected format like '2026Q3'"
            )));
        }

        let year: i32 = year
            .parse()
            .map_err(|_| FreshdeskError::Configuration(format!("Invalid year in quarter '{s}'")))?;

        let quarter: u8 = quarter.parse().map_err(|_| {
            FreshdeskError::Configuration(format!("Invalid quarter number in '{s}'"))
        })?;

        if !(1..=4).contains(&quarter) {
            return Err(FreshdeskError::Configuration(format!(
                "Quarter must be between 1 and 4, got {quarter}"
            )));
        }

        Ok(Self { year, quarter })
    }

    /// Date bounds for Freshdesk API query.
    /// Returns (`start_day_before`, `end_day_after`) for:
    /// `created_at:>'<start_day_before>' AND created_at:<'<end_day_after>'`.
    ///
    /// # Errors
    /// Returns a configuration error if the quarter number is outside 1 through 4.
    pub fn search_date_bounds(&self) -> Result<(&'static str, &'static str, String, String)> {
        Ok(match self.quarter {
            1 => (
                "01-01",
                "03-31",
                format!("{}-12-31", i64::from(self.year).saturating_sub(1)),
                format!("{}-04-01", self.year),
            ),
            2 => (
                "04-01",
                "06-30",
                format!("{}-03-31", self.year),
                format!("{}-07-01", self.year),
            ),
            3 => (
                "07-01",
                "09-30",
                format!("{}-06-30", self.year),
                format!("{}-10-01", self.year),
            ),
            4 => (
                "10-01",
                "12-31",
                format!("{}-09-30", self.year),
                format!("{}-01-01", i64::from(self.year).saturating_add(1)),
            ),
            quarter => {
                return Err(FreshdeskError::Configuration(format!(
                    "Quarter must be between 1 and 4, got {quarter}"
                )));
            }
        })
    }

    #[must_use]
    /// Formats the quarter as a year and quarter code.
    pub fn to_string_code(&self) -> String {
        format!("{}Q{}", self.year, self.quarter)
    }
}

/// Parses a comma-separated product list into a lowercased set for
/// case-insensitive lookup. Returns `None` when the input is empty or
/// contains only separators.
#[must_use]
pub fn parse_product_set(raw: &str) -> Option<HashSet<String>> {
    let set: HashSet<String> = raw
        .split(',')
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty())
        .collect();
    (!set.is_empty()).then_some(set)
}

/// Reads a comma-separated product list from an environment variable.
/// Returns `None` when the variable is unset, empty, or only separators.
#[must_use]
pub fn product_set_from_env(key: &str) -> Option<HashSet<String>> {
    parse_product_set(&std::env::var(key).ok()?)
}

/// Returns true if the product is in the configured "In Charge" set.
///
/// The set is supplied via the `FD_DEFAULT_IN_CHARGE_PRODUCTS` environment
/// variable as comma-separated product names. No products are pre-configured
/// in the code, so this repository ships tenant-agnostic defaults.
#[must_use]
pub fn is_default_in_charge(product: &str) -> bool {
    product_set_from_env("FD_DEFAULT_IN_CHARGE_PRODUCTS")
        .is_some_and(|set| set.contains(&product.trim().to_lowercase()))
}

/// Returns true if the product is in the given in-charge set.
#[must_use]
pub fn is_in_product_set<S: std::hash::BuildHasher>(
    product: &str,
    set: &HashSet<String, S>,
) -> bool {
    set.contains(&product.trim().to_lowercase())
}

/// Statistics for a single product in a quarter.
#[derive(Debug, Clone, Default)]
pub struct ProductQuarterReport {
    /// Product name represented by this row.
    pub product: String,
    /// Number of tickets for the product.
    pub total_tickets: u64,
    /// Number of overdue tickets for the product.
    pub total_overdue: u64,
    /// Identifiers of the overdue tickets.
    pub overdue_ticket_ids: Vec<u64>,
}

impl ProductQuarterReport {
    #[must_use]
    /// Joins overdue ticket identifiers for display.
    pub fn overdue_ids_string(&self) -> String {
        self.overdue_ticket_ids
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(", ")
    }
}

/// Aggregated report data for a quarter.
#[derive(Debug, Clone)]
pub struct QuarterlyReportData {
    /// Calendar quarter covered by the report.
    pub quarter: Quarter,
    /// Per-product ticket statistics.
    pub products: Vec<ProductQuarterReport>,
}

impl QuarterlyReportData {
    /// Collects report data from Freshdesk for the given quarter.
    ///
    /// # Errors
    /// Returns an error if the quarter is invalid or Freshdesk requests fail.
    pub async fn collect(client: &FreshdeskClient, quarter: Quarter) -> Result<Self> {
        let (_start_label, _end_label, start_day_before, end_day_after) =
            quarter.search_date_bounds()?;

        info!(
            "Collecting quarterly report data for {} ({} to {})...",
            quarter.to_string_code(),
            start_day_before,
            end_day_after
        );

        // 1. Get all configured product components
        let mut components = client.get_components_choices().await?;
        if components.is_empty() {
            components = vec!["Uncategorized".to_string()];
        }

        // 2. Fetch all overdue tickets in this quarter to group by component and collect IDs
        info!(
            "Fetching overdue tickets for quarter {}...",
            quarter.to_string_code()
        );
        let mut overdue_by_product: HashMap<String, Vec<u64>> = HashMap::new();

        // A ticket counts as overdue only when it breached *both* its TTR SLA
        // and its L3 escalation SLA. Lucene cannot compare two fields
        // (`cf__l3_time_actual:>cf__l3_time_allowed` is rejected with 400), so
        // the query matches the upstream `cf__l3_violated` automation field,
        // which encodes exactly `_L3 Time Actual > _L3 Time Allowed`.
        // `tests/live_tests.rs` guards that equivalence.
        for page in 1..=10 {
            let overdue_query = format!(
                "created_at:>'{start_day_before}' AND created_at:<'{end_day_after}' \
                 AND (cf_ttr_overdue:'Yes' AND cf__l3_violated:'Yes')"
            );

            let search_query = crate::query::SearchTicketsQuery::new(overdue_query).page(page);
            let search_res = client.search_tickets(&search_query).await?;

            if search_res.results.is_empty() {
                break;
            }

            let total = search_res.total;
            for t in search_res.results {
                let comp = t
                    .primary_component()
                    .unwrap_or_else(|| "Uncategorized".to_string());
                overdue_by_product.entry(comp).or_default().push(t.id);
            }

            if usize::try_from(page.saturating_mul(30)).unwrap_or(usize::MAX) >= total {
                break;
            }
        }

        // 3. Fetch total ticket counts for each component concurrently (batch size 4)
        info!(
            "Fetching total ticket counts for {} products...",
            components.len()
        );
        let mut total_by_product: HashMap<String, u64> = HashMap::new();

        let batch_size = 4;
        for chunk in components.chunks(batch_size) {
            let mut tasks = Vec::new();
            for comp in chunk {
                let comp_name = comp.clone();
                let q_str = format!(
                    "created_at:>'{start_day_before}' AND created_at:<'{end_day_after}' AND cf__components:'{comp_name}'"
                );
                let q = crate::query::SearchTicketsQuery::new(q_str);
                tasks.push(async move {
                    let res = client.search_tickets(&q).await;
                    (
                        comp_name,
                        res.map_or(0, |r| u64::try_from(r.total).unwrap_or(u64::MAX)),
                    )
                });
            }

            let results = futures_util_join(tasks).await;
            for (comp, total) in results {
                total_by_product.insert(comp, total);
            }
        }

        // Include any components found in overdue that weren't in choices list
        for comp in overdue_by_product.keys() {
            if !components.contains(comp) {
                components.push(comp.clone());
            }
        }

        // Assemble product reports
        let mut product_reports: Vec<ProductQuarterReport> = components
            .into_iter()
            .map(|comp| {
                let total = total_by_product.get(&comp).copied().unwrap_or(0);
                let overdue_ids = overdue_by_product.get(&comp).cloned().unwrap_or_default();
                let overdue_count = u64::try_from(overdue_ids.len()).unwrap_or(u64::MAX);

                ProductQuarterReport {
                    product: comp,
                    total_tickets: total.max(overdue_count),
                    total_overdue: overdue_count,
                    overdue_ticket_ids: overdue_ids,
                }
            })
            .collect();

        // Sort: products with tickets first (descending by total tickets), then alphabetically
        product_reports.sort_by(|a, b| {
            b.total_tickets
                .cmp(&a.total_tickets)
                .then_with(|| a.product.cmp(&b.product))
        });

        Ok(Self {
            quarter,
            products: product_reports,
        })
    }

    /// Generates the Excel file using `rust_xlsxwriter` according to the requested layout.
    ///
    /// # Errors
    /// Returns an error if the workbook cannot be generated or saved.
    pub fn write_excel(&self, path: &Path) -> Result<()> {
        let mut workbook = Workbook::new();
        let worksheet = workbook.add_worksheet();
        worksheet
            .set_name(format!("{} Report", self.quarter.to_string_code()))
            .map_err(|e| FreshdeskError::Configuration(e.to_string()))?;

        // Formatting styles
        let header_format = Format::new()
            .set_bold()
            .set_background_color(Color::RGB(0x001F_4E78)) // Dark blue
            .set_font_color(Color::White)
            .set_align(FormatAlign::Center)
            .set_align(FormatAlign::VerticalCenter)
            .set_border(FormatBorder::Thin);

        let data_format = Format::new()
            .set_align(FormatAlign::Left)
            .set_align(FormatAlign::VerticalCenter)
            .set_border(FormatBorder::Thin);

        let number_format = Format::new()
            .set_align(FormatAlign::Right)
            .set_align(FormatAlign::VerticalCenter)
            .set_border(FormatBorder::Thin);

        let percent_format = Format::new()
            .set_align(FormatAlign::Right)
            .set_align(FormatAlign::VerticalCenter)
            .set_border(FormatBorder::Thin)
            .set_num_format("0.00%");

        // 1. Write headers (Row 0, 0-indexed)
        worksheet
            .write_with_format(0, 0, "In Charge", &header_format)
            .map_err(|e| FreshdeskError::Configuration(e.to_string()))?;
        worksheet
            .write_with_format(0, 1, "Product", &header_format)
            .map_err(|e| FreshdeskError::Configuration(e.to_string()))?;
        worksheet
            .write_with_format(0, 2, "Total Tickets", &header_format)
            .map_err(|e| FreshdeskError::Configuration(e.to_string()))?;
        worksheet
            .write_with_format(0, 3, "Total Overdue Ticket", &header_format)
            .map_err(|e| FreshdeskError::Configuration(e.to_string()))?;
        worksheet
            .write_with_format(0, 4, "Overdue Rate", &header_format)
            .map_err(|e| FreshdeskError::Configuration(e.to_string()))?;
        worksheet
            .write_with_format(0, 5, "Overdue Tickets", &header_format)
            .map_err(|e| FreshdeskError::Configuration(e.to_string()))?;

        // 2. Write data rows.
        // Resolve the in-charge set once (it comes from the environment) rather
        // than re-reading and re-parsing it for every product row.
        let in_charge = product_set_from_env("FD_DEFAULT_IN_CHARGE_PRODUCTS");
        for (i, p) in self.products.iter().enumerate() {
            let row = u32::try_from(i)
                .ok()
                .and_then(|n| n.checked_add(1))
                .ok_or_else(|| {
                    FreshdeskError::Configuration(
                        "Too many products for an Excel report".to_string(),
                    )
                })?;
            let excel_row = row.checked_add(1).ok_or_else(|| {
                FreshdeskError::Configuration("Too many products for an Excel report".to_string())
            })?; // 1-indexed for Excel formulas

            // In Charge: Checkbox. Defaults to TRUE only for products in the
            // configured set (FALSE for all others, and for every product when
            // the variable is unset).
            let checked = in_charge
                .as_ref()
                .is_some_and(|set| is_in_product_set(&p.product, set));
            worksheet
                .insert_checkbox(row, 0, checked)
                .map_err(|e| FreshdeskError::Configuration(e.to_string()))?;

            // Product name
            worksheet
                .write_with_format(row, 1, &p.product, &data_format)
                .map_err(|e| FreshdeskError::Configuration(e.to_string()))?;

            // Total Tickets
            worksheet
                .write_with_format(row, 2, p.total_tickets, &number_format)
                .map_err(|e| FreshdeskError::Configuration(e.to_string()))?;

            // Total Overdue Ticket
            worksheet
                .write_with_format(row, 3, p.total_overdue, &number_format)
                .map_err(|e| FreshdeskError::Configuration(e.to_string()))?;

            // Overdue Rate formula for this product row: =IF(C{row}>0, D{row}/C{row}, 0)
            let row_rate_formula = format!("=IF(C{excel_row}>0, D{excel_row}/C{excel_row}, 0)");
            worksheet
                .write_formula_with_format(row, 4, row_rate_formula.as_str(), &percent_format)
                .map_err(|e| FreshdeskError::Configuration(e.to_string()))?;

            // Overdue Tickets (list of ticket IDs separated by ", ")
            worksheet
                .write_with_format(row, 5, p.overdue_ids_string(), &data_format)
                .map_err(|e| FreshdeskError::Configuration(e.to_string()))?;
        }
        self.write_summary(worksheet)?;

        // Save workbook
        workbook.save(path).map_err(|e| {
            FreshdeskError::Configuration(format!("Failed to save Excel file: {e}"))
        })?;

        info!(
            "Successfully generated quarterly report Excel file at {:?}",
            path
        );
        Ok(())
    }

    /// Writes the report summary to an Excel worksheet.
    fn write_summary(&self, worksheet: &mut rust_xlsxwriter::Worksheet) -> Result<()> {
        let num_products = self.products.len();
        let rate_label_format = Format::new()
            .set_bold()
            .set_background_color(Color::RGB(0x00D9_E1F2))
            .set_align(FormatAlign::Center)
            .set_align(FormatAlign::VerticalCenter)
            .set_border(FormatBorder::Medium);
        let rate_value_format = Format::new()
            .set_bold()
            .set_font_size(12)
            .set_background_color(Color::RGB(0x00FF_F2CC))
            .set_align(FormatAlign::Center)
            .set_align(FormatAlign::VerticalCenter)
            .set_border(FormatBorder::Medium)
            .set_num_format("0.00%");
        // 3. Right-side Overdue Rate calculation
        // Placed in Column H (7) and Column I (8)
        let last_row = if num_products > 0 {
            u32::try_from(num_products)
                .ok()
                .and_then(|n| n.checked_add(1))
                .ok_or_else(|| {
                    FreshdeskError::Configuration(
                        "Too many products for an Excel report".to_string(),
                    )
                })?
        } else {
            2
        };

        // Header and formula
        worksheet
            .write_with_format(0, 7, "Overdue Rate", &rate_label_format)
            .map_err(|e| FreshdeskError::Configuration(e.to_string()))?;

        // Formula: =IF(SUMIF(A2:A{last}, TRUE, C2:C{last})>0, SUMIF(A2:A{last}, TRUE, D2:D{last})/SUMIF(A2:A{last}, TRUE, C2:C{last}), 0)
        let formula = format!(
            "=IF(SUMIF(A2:A{last_row}, TRUE, C2:C{last_row})>0, SUMIF(A2:A{last_row}, TRUE, D2:D{last_row})/SUMIF(A2:A{last_row}, TRUE, C2:C{last_row}), 0)"
        );

        worksheet
            .write_formula_with_format(0, 8, formula.as_str(), &rate_value_format)
            .map_err(|e| FreshdeskError::Configuration(e.to_string()))?;

        // Explanatory breakdown rows underneath
        let label_fmt = Format::new()
            .set_align(FormatAlign::Left)
            .set_border(FormatBorder::Thin);
        let val_fmt = Format::new()
            .set_align(FormatAlign::Right)
            .set_border(FormatBorder::Thin);

        worksheet
            .write_with_format(2, 7, "Checked Total Tickets", &label_fmt)
            .map_err(|e| FreshdeskError::Configuration(e.to_string()))?;
        let formula_total = format!("=SUMIF(A2:A{last_row}, TRUE, C2:C{last_row})");
        worksheet
            .write_formula_with_format(2, 8, formula_total.as_str(), &val_fmt)
            .map_err(|e| FreshdeskError::Configuration(e.to_string()))?;

        worksheet
            .write_with_format(3, 7, "Checked Overdue Tickets", &label_fmt)
            .map_err(|e| FreshdeskError::Configuration(e.to_string()))?;
        let formula_overdue = format!("=SUMIF(A2:A{last_row}, TRUE, D2:D{last_row})");
        worksheet
            .write_formula_with_format(3, 8, formula_overdue.as_str(), &val_fmt)
            .map_err(|e| FreshdeskError::Configuration(e.to_string()))?;

        worksheet
            .write_with_format(4, 7, "Checked Products Count", &label_fmt)
            .map_err(|e| FreshdeskError::Configuration(e.to_string()))?;
        let formula_count = format!("=COUNTIF(A2:A{last_row}, TRUE)");
        worksheet
            .write_formula_with_format(4, 8, formula_count.as_str(), &val_fmt)
            .map_err(|e| FreshdeskError::Configuration(e.to_string()))?;

        // 4. Set column widths for polished presentation
        worksheet
            .set_column_width(0, 12) // In Charge
            .map_err(|e| FreshdeskError::Configuration(e.to_string()))?;
        worksheet
            .set_column_width(1, 24) // Product
            .map_err(|e| FreshdeskError::Configuration(e.to_string()))?;
        worksheet
            .set_column_width(2, 16) // Total Tickets
            .map_err(|e| FreshdeskError::Configuration(e.to_string()))?;
        worksheet
            .set_column_width(3, 22) // Total Overdue Ticket
            .map_err(|e| FreshdeskError::Configuration(e.to_string()))?;
        worksheet
            .set_column_width(4, 16) // Overdue Rate
            .map_err(|e| FreshdeskError::Configuration(e.to_string()))?;
        worksheet
            .set_column_width(5, 45) // Overdue Tickets
            .map_err(|e| FreshdeskError::Configuration(e.to_string()))?;
        worksheet
            .set_column_width(6, 4) // spacer column
            .map_err(|e| FreshdeskError::Configuration(e.to_string()))?;
        worksheet
            .set_column_width(7, 24) // Summary label
            .map_err(|e| FreshdeskError::Configuration(e.to_string()))?;
        worksheet
            .set_column_width(8, 16) // Summary value
            .map_err(|e| FreshdeskError::Configuration(e.to_string()))?;
        Ok(())
    }
}

/// Awaits each future and collects its output in input order.
async fn futures_util_join<F, T>(futures: Vec<F>) -> Vec<T>
where
    F: Future<Output = T>,
{
    let mut outputs = Vec::new();
    for f in futures {
        outputs.push(f.await);
    }
    outputs
}
