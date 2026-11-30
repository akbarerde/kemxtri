//! Read models built from the modules' public APIs.

pub mod financial;
pub mod purchasing;
pub mod sales;
pub mod stock;

use std::collections::BTreeMap;

use kemxtri_kernel::message::Message;
use serde::Serialize;
use time::{Date, UtcOffset};

use kemxtri_postgres::error::CommandError;

#[derive(Clone, Copy)]
pub struct Period {
    from: Date,
    to: Date,
}

impl Period {
    pub fn new(from: &str, to: &str) -> Result<Self, CommandError> {
        let from = date(from, "from")?;
        let to = date(to, "to")?;
        if from > to {
            return Err(CommandError::validation(
                "to",
                Message::new("error.reports.invalidRange"),
            ));
        }
        Ok(Self { from, to })
    }
}

/// The UI's offset from UTC in minutes, east positive.
pub fn offset(minutes: i32) -> Result<UtcOffset, CommandError> {
    UtcOffset::from_whole_seconds(minutes.saturating_mul(60)).map_err(|_| {
        CommandError::validation(
            "utcOffsetMinutes",
            Message::new("error.finance.invalidOffset"),
        )
    })
}

pub fn date(value: &str, field: &str) -> Result<Date, CommandError> {
    let invalid = || CommandError::validation(field, Message::new("error.reports.invalidDate"));
    let bytes = value.as_bytes();
    if bytes.len() != 10
        || !bytes.iter().enumerate().all(|(index, byte)| {
            if index == 4 || index == 7 {
                *byte == b'-'
            } else {
                byte.is_ascii_digit()
            }
        })
    {
        return Err(invalid());
    }
    let year = value[..4].parse().map_err(|_| invalid())?;
    let month = value[5..7].parse::<u8>().map_err(|_| invalid())?;
    let day = value[8..].parse().map_err(|_| invalid())?;
    if year == 0 {
        return Err(invalid());
    }
    Date::from_calendar_date(year, month.try_into().map_err(|_| invalid())?, day)
        .map_err(|_| invalid())
}

#[derive(Serialize)]
#[cfg_attr(feature = "client-types", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct TradeReportAmounts {
    subtotal_sen: String,
    tax_sen: String,
    total_sen: String,
    paid_sen: String,
    outstanding_sen: String,
}

#[derive(Serialize)]
#[cfg_attr(feature = "client-types", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct TradeReportTotals {
    count: u32,
    amounts: TradeReportAmounts,
}

#[derive(Serialize)]
#[cfg_attr(feature = "client-types", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct TradeReportDocument {
    id: String,
    number: String,
    date: String,
    party_code: String,
    party_name: String,
    amounts: TradeReportAmounts,
}

#[derive(Serialize)]
#[cfg_attr(feature = "client-types", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct TradeReportGroup {
    id: Option<String>,
    code: Option<String>,
    name: Option<String>,
    totals: TradeReportTotals,
}

#[derive(Clone, Copy)]
struct TradeAmounts {
    subtotal_sen: i64,
    tax_sen: i64,
    total_sen: i64,
    paid_sen: i64,
}

#[derive(Default)]
struct Totals {
    count: u32,
    subtotal_sen: i128,
    tax_sen: i128,
    total_sen: i128,
    paid_sen: i128,
}

impl Totals {
    fn add(&mut self, amounts: TradeAmounts) {
        self.count += 1;
        self.subtotal_sen += i128::from(amounts.subtotal_sen);
        self.tax_sen += i128::from(amounts.tax_sen);
        self.total_sen += i128::from(amounts.total_sen);
        self.paid_sen += i128::from(amounts.paid_sen);
    }

    fn dto(self) -> TradeReportTotals {
        TradeReportTotals {
            count: self.count,
            amounts: TradeReportAmounts {
                subtotal_sen: self.subtotal_sen.to_string(),
                tax_sen: self.tax_sen.to_string(),
                total_sen: self.total_sen.to_string(),
                paid_sen: self.paid_sen.to_string(),
                outstanding_sen: (self.total_sen - self.paid_sen).to_string(),
            },
        }
    }
}

impl TradeAmounts {
    fn dto(self) -> TradeReportAmounts {
        let mut totals = Totals::default();
        totals.add(self);
        totals.dto().amounts
    }
}

#[derive(Default)]
struct Groups(BTreeMap<Option<String>, Group>);

#[derive(Default)]
struct Group {
    code: Option<String>,
    name: Option<String>,
    totals: Totals,
}

impl Groups {
    fn add(
        &mut self,
        id: Option<String>,
        code: Option<String>,
        name: Option<String>,
        amounts: TradeAmounts,
    ) {
        let group = self.0.entry(id).or_default();
        group.code = code;
        group.name = name;
        group.totals.add(amounts);
    }

    fn rows(self) -> Vec<TradeReportGroup> {
        let mut groups: Vec<_> = self.0.into_iter().collect();
        groups.sort_by(|(_, a), (_, b)| {
            b.totals
                .total_sen
                .cmp(&a.totals.total_sen)
                .then_with(|| a.name.cmp(&b.name))
        });
        groups
            .into_iter()
            .map(|(id, group)| TradeReportGroup {
                id,
                code: group.code,
                name: group.name,
                totals: group.totals.dto(),
            })
            .collect()
    }
}

#[derive(Serialize)]
#[cfg_attr(feature = "client-types", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct TradeAgingDocument {
    id: String,
    number: String,
    party_code: String,
    party_name: String,
    due_date: String,
    days_past_due: u32,
    outstanding_sen: String,
}

#[derive(Serialize)]
#[cfg_attr(feature = "client-types", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct TradeAgingReport {
    not_due: String,
    d1to30: String,
    d31to60: String,
    d61to90: String,
    over90: String,
    total_sen: String,
    documents: Vec<TradeAgingDocument>,
}

#[derive(Default)]
struct Aging {
    buckets: [i128; 5],
    documents: Vec<TradeAgingDocument>,
}

impl Aging {
    fn add(
        &mut self,
        as_of: Date,
        id: String,
        number: String,
        party: (String, String),
        due_date: String,
        outstanding_sen: i64,
    ) -> Result<(), CommandError> {
        let days = (as_of - date(&due_date, "dueDate")?).whole_days().max(0) as u32;
        let bucket = match days {
            0 => 0,
            1..=30 => 1,
            31..=60 => 2,
            61..=90 => 3,
            _ => 4,
        };
        self.buckets[bucket] += i128::from(outstanding_sen);
        self.documents.push(TradeAgingDocument {
            id,
            number,
            party_code: party.0,
            party_name: party.1,
            due_date,
            days_past_due: days,
            outstanding_sen: outstanding_sen.to_string(),
        });
        Ok(())
    }

    fn dto(mut self) -> TradeAgingReport {
        self.documents.sort_by(|a, b| {
            a.due_date
                .cmp(&b.due_date)
                .then_with(|| a.number.cmp(&b.number))
        });
        let total: i128 = self.buckets.iter().sum();
        let [not_due, d1to30, d31to60, d61to90, over90] = self.buckets.map(|n| n.to_string());
        TradeAgingReport {
            not_due,
            d1to30,
            d31to60,
            d61to90,
            over90,
            total_sen: total.to_string(),
            documents: self.documents,
        }
    }
}
