use kemxtri_postgres::{expected_version, is_unique_violation};

use super::{Finance, new_id};
use crate::{
    AccountRole, EntryDto, EntryLineDto, EntryStatus, EntrySummaryDto, FinanceError, JournalFilter,
    JournalInput, PostingLine,
    domain::{
        EXPENSE, MANUAL, OPENING, TRANSFER, balanced, date, date_range, invalid, line_amounts,
        line_memo, memo, sen,
    },
    infrastructure::journal::{self, NumberKind},
};

impl Finance<'_, '_> {
    pub fn list_entries(
        &self,
        filter: &JournalFilter,
    ) -> Result<Vec<EntrySummaryDto>, FinanceError> {
        date_range(&filter.dates)?;
        Ok(journal::list(self.tx, filter)?)
    }

    pub fn get_entry(&self, id: &str) -> Result<EntryDto, FinanceError> {
        let entry = self.entry(id)?;
        let lines = journal::lines(self.tx, id)?
            .into_iter()
            .map(|line| EntryLineDto {
                account_id: line.account_id,
                debit_sen: line.debit_sen.to_string(),
                credit_sen: line.credit_sen.to_string(),
                memo: line.memo,
            })
            .collect();
        Ok(EntryDto { entry, lines })
    }

    pub fn has_source_entry(&self, source: &str, source_id: &str) -> Result<bool, FinanceError> {
        Ok(self.entry_for_source(source, source_id)?.is_some())
    }

    /// Finds the original entry, including one that has been reversed.
    pub fn entry_for_source(
        &self,
        source: &str,
        source_id: &str,
    ) -> Result<Option<EntrySummaryDto>, FinanceError> {
        Ok(journal::source_entry(self.tx, source, source_id)?)
    }

    /// Net debit less credit, including both the original entries and reversals.
    pub fn sources_balance(
        &self,
        account_id: &str,
        sources: &[&str],
        source_id_prefix: &str,
    ) -> Result<i64, FinanceError> {
        Ok(journal::sources_balance(
            self.tx,
            account_id,
            sources,
            source_id_prefix,
        )?)
    }

    pub fn create_entry(&self, on_date: &str) -> Result<EntrySummaryDto, FinanceError> {
        date(on_date)?;
        self.atomically(|| {
            let draft = EntrySummaryDto {
                id: new_id(),
                number: NumberKind::Journal.next(self.tx, self.year()?)?,
                date: on_date.into(),
                memo: String::new(),
                source: MANUAL.into(),
                source_id: None,
                status: EntryStatus::Draft,
                reversal_of: None,
                version: 1.0,
            };
            journal::insert(self.tx, self.audit, &draft)?;
            Ok(draft)
        })
    }

    pub fn save_entry(&self, id: &str, input: JournalInput) -> Result<(), FinanceError> {
        date(&input.date)?;
        let entry_memo = memo(&input.memo)?;
        let expected = expected_version(input.expected_version);
        self.atomically(|| {
            journal::lock(self.tx, id)?;
            self.manual_draft(id)?;
            let mut lines = Vec::with_capacity(input.lines.len());
            for line in input.lines {
                let debit = sen(&line.debit_sen)?;
                let credit = sen(&line.credit_sen)?;
                line_amounts(debit, credit)?;
                self.postable_account(&line.account_id)?;
                lines.push(PostingLine {
                    account_id: line.account_id,
                    debit_sen: debit,
                    credit_sen: credit,
                    memo: line_memo(&line.memo)?.into(),
                });
            }
            if !journal::save_draft(
                self.tx,
                self.audit,
                id,
                &input.date,
                entry_memo,
                &lines,
                expected,
            )? {
                return Err(FinanceError::VersionConflict);
            }
            Ok(())
        })
    }

    pub fn delete_entry(&self, id: &str) -> Result<(), FinanceError> {
        self.atomically(|| {
            journal::lock(self.tx, id)?;
            self.manual_draft(id)?;
            Ok(journal::delete_draft(self.tx, self.audit, id)?)
        })
    }

    pub fn post_entry_by_id(&self, id: &str) -> Result<(), FinanceError> {
        self.atomically(|| {
            journal::lock(self.tx, id)?;
            self.manual_draft(id)?;
            let lines = self.posting_lines(id)?;
            balanced(&lines)?;
            for line in lines {
                let account = self.postable_account(&line.account_id)?;
                // Stock and goods-received-not-billed are kept by their
                // documents: Persediaan must equal Inventory's stock value.
                if matches!(
                    account.role,
                    Some(AccountRole::Inventory | AccountRole::UnbilledPayable)
                ) {
                    return Err(invalid("accountId", "error.finance.documentAccount"));
                }
            }
            Ok(journal::set_status(
                self.tx,
                self.audit,
                id,
                EntryStatus::Posted,
            )?)
        })
    }

    pub fn reverse_entry(&self, id: &str, on_date: &str) -> Result<String, FinanceError> {
        self.atomically(|| {
            let entry = self.entry(id)?;
            if entry.source != MANUAL {
                return Err(FinanceError::Rule("error.finance.reverseAtSource"));
            }
            self.reverse_posted(entry, on_date)
        })
    }

    /// Posts a source document once. Drop the caller's transaction to roll it back with the source.
    pub fn post_entry(
        &self,
        source: &str,
        source_id: &str,
        on_date: &str,
        entry_memo: &str,
        lines: &[PostingLine],
    ) -> Result<String, FinanceError> {
        validate_external_source(source, source_id)?;
        self.atomically(|| self.post_document(source, source_id, on_date, entry_memo, lines))
    }

    /// Reverses the original posting for the given source document.
    pub fn reverse_source(
        &self,
        source: &str,
        source_id: &str,
        on_date: &str,
    ) -> Result<String, FinanceError> {
        validate_external_source(source, source_id)?;
        self.atomically(|| self.reverse_document(source, source_id, on_date))
    }

    pub(super) fn post_document(
        &self,
        source: &str,
        source_id: &str,
        on_date: &str,
        entry_memo: &str,
        lines: &[PostingLine],
    ) -> Result<String, FinanceError> {
        date(on_date)?;
        let entry_memo = memo(entry_memo)?;
        if source != OPENING && journal::source_entry(self.tx, source, source_id)?.is_some() {
            return Err(FinanceError::Rule("error.finance.sourcePosted"));
        }
        balanced(lines)?;
        let mut saved = Vec::with_capacity(lines.len());
        for line in lines {
            self.postable_account(&line.account_id)?;
            saved.push(PostingLine {
                memo: line_memo(&line.memo)?.into(),
                ..line.clone()
            });
        }
        let entry = EntrySummaryDto {
            id: new_id(),
            number: NumberKind::Journal.next(self.tx, self.year()?)?,
            date: on_date.into(),
            memo: entry_memo.into(),
            source: source.into(),
            source_id: Some(source_id.into()),
            status: EntryStatus::Posted,
            reversal_of: None,
            version: 1.0,
        };
        // A second posting of one source that slipped past the check above
        // (another transaction committed first) hits the unique index.
        match journal::insert(self.tx, self.audit, &entry) {
            Err(crate::infrastructure::StoreError::Postgres(error))
                if is_unique_violation(&error) =>
            {
                return Err(FinanceError::Rule("error.finance.sourcePosted"));
            }
            other => other?,
        }
        journal::add_lines(self.tx, self.audit, &entry.id, &saved)?;
        Ok(entry.id)
    }

    pub(super) fn reverse_document(
        &self,
        source: &str,
        source_id: &str,
        on_date: &str,
    ) -> Result<String, FinanceError> {
        let entry = journal::source_entry(self.tx, source, source_id)?
            .ok_or(FinanceError::NotFound("error.finance.entryMissing"))?;
        self.reverse_posted(entry, on_date)
    }

    pub(super) fn reverse_posted(
        &self,
        entry: EntrySummaryDto,
        on_date: &str,
    ) -> Result<String, FinanceError> {
        date(on_date)?;
        // Two people reversing one entry queue here; the second finds it reversed.
        journal::lock(self.tx, &entry.id)?;
        let entry = self.entry(&entry.id)?;
        if entry.status != EntryStatus::Posted || entry.reversal_of.is_some() {
            return Err(FinanceError::Rule("error.finance.entryCannotReverse"));
        }
        // Both are validated YYYY-MM-DD, so text order is date order.
        if on_date < entry.date.as_str() {
            return Err(invalid("date", "error.finance.reverseBeforeEntry"));
        }
        let mut lines = self.posting_lines(&entry.id)?;
        // A historical line may refer to an account that has since closed or gained children.
        for line in &mut lines {
            std::mem::swap(&mut line.debit_sen, &mut line.credit_sen);
        }
        let reversal = EntrySummaryDto {
            id: new_id(),
            number: NumberKind::Journal.next(self.tx, self.year()?)?,
            date: on_date.into(),
            version: 1.0,
            // Language-neutral marker; the UI shows it translated (memoText).
            memo: format!("Reversal of {}", entry.number),
            status: EntryStatus::Posted,
            reversal_of: Some(entry.id.clone()),
            ..entry
        };
        journal::insert(self.tx, self.audit, &reversal)?;
        journal::add_lines(self.tx, self.audit, &reversal.id, &lines)?;
        journal::set_status(self.tx, self.audit, &entry.id, EntryStatus::Reversed)?;
        Ok(reversal.id)
    }

    pub(super) fn entry(&self, id: &str) -> Result<EntrySummaryDto, FinanceError> {
        journal::find(self.tx, id)?.ok_or(FinanceError::NotFound("error.finance.entryMissing"))
    }

    fn manual_draft(&self, id: &str) -> Result<(), FinanceError> {
        let entry = self.entry(id)?;
        if entry.status != EntryStatus::Draft || entry.source != MANUAL {
            return Err(FinanceError::Rule("error.finance.entryLocked"));
        }
        Ok(())
    }

    fn posting_lines(&self, id: &str) -> Result<Vec<PostingLine>, FinanceError> {
        journal::lines(self.tx, id)?
            .into_iter()
            .map(|line| {
                Ok(PostingLine {
                    account_id: line
                        .account_id
                        .ok_or_else(|| invalid("accountId", "error.finance.chooseAccount"))?,
                    debit_sen: line.debit_sen,
                    credit_sen: line.credit_sen,
                    memo: line.memo,
                })
            })
            .collect()
    }
}

fn validate_external_source(source: &str, source_id: &str) -> Result<(), FinanceError> {
    if matches!(source, MANUAL | OPENING | TRANSFER | EXPENSE)
        || source.is_empty()
        || !source
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
        || source_id.trim().is_empty()
    {
        return Err(invalid("source", "error.finance.invalidSource"));
    }
    Ok(())
}
