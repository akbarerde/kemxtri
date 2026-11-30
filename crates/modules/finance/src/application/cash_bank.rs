use super::{Finance, new_id};
use crate::{
    AccountRole, CashBankAccountDto, DateRange, FinanceError, PostingLine, StatementDto,
    TransferDto, TransferInput, TransferStatus,
    domain::{OPENING, TRANSFER, date, date_range, invalid, memo, positive, sen, signed_balance},
    infrastructure::{cash_bank, journal::NumberKind},
};

impl Finance<'_, '_> {
    pub fn cash_bank_accounts(&self) -> Result<Vec<CashBankAccountDto>, FinanceError> {
        let mut openings = cash_bank::openings(self.tx)?;
        Ok(self
            .list_accounts()?
            .into_iter()
            .filter(|account| account.active && account.cash_bank)
            .map(|account| CashBankAccountDto {
                opening: openings.remove(&account.id),
                account,
            })
            .collect())
    }

    pub fn set_opening_balance(
        &self,
        id: &str,
        on_date: &str,
        amount_sen: &str,
    ) -> Result<String, FinanceError> {
        date(on_date)?;
        let amount = sen(amount_sen)?;
        let magnitude = amount
            .checked_abs()
            .ok_or_else(|| invalid("amountSen", "error.finance.moneyOverflow"))?;
        self.atomically(|| {
            // One opening balance at a time per account.
            crate::infrastructure::accounts::lock(self.tx, id)?;
            let account = self.cash_account(id)?;
            let counterpart = self.account_for_role(AccountRole::OpeningBalance)?;
            if counterpart == id {
                return Err(FinanceError::Rule("error.finance.openingCounterpart"));
            }
            if let Some(opening_id) = cash_bank::current_opening(self.tx, id)? {
                let opening = self.entry(&opening_id)?;
                // Cancel the old opening on its original date so earlier statements stay consistent.
                let opening_date = opening.date.clone();
                let reversal = self.reverse_posted(opening, &opening_date)?;
                // 0 clears the opening balance: only the reversal remains.
                if magnitude == 0 {
                    return Ok(reversal);
                }
            }
            positive(magnitude)?;
            let (debit, credit) = if signed_balance(i128::from(amount), account.normal_balance) > 0
            {
                (id.into(), counterpart)
            } else {
                (counterpart, id.into())
            };
            self.post_document(
                OPENING,
                id,
                on_date,
                "",
                &[
                    PostingLine::debit(debit, magnitude),
                    PostingLine::credit(credit, magnitude),
                ],
            )
        })
    }

    pub fn list_transfers(&self) -> Result<Vec<TransferDto>, FinanceError> {
        Ok(cash_bank::transfers(self.tx)?)
    }

    pub fn create_transfer(&self, input: TransferInput) -> Result<TransferDto, FinanceError> {
        date(&input.date)?;
        let amount = positive(sen(&input.amount_sen)?)?;
        let transfer_memo = memo(&input.memo)?;
        self.atomically(|| {
            if input.from_account_id == input.to_account_id {
                return Err(invalid("toAccountId", "error.finance.sameTransferAccount"));
            }
            self.cash_account(&input.from_account_id)?;
            self.cash_account(&input.to_account_id)?;
            let id = new_id();
            let number = NumberKind::Transfer.next(self.tx, self.year()?)?;
            let entry_id = self.post_document(
                TRANSFER,
                &id,
                &input.date,
                transfer_memo,
                &[
                    PostingLine::debit(input.to_account_id.clone(), amount),
                    PostingLine::credit(input.from_account_id.clone(), amount),
                ],
            )?;
            let transfer = TransferDto {
                id,
                number,
                date: input.date,
                from_account_id: input.from_account_id,
                to_account_id: input.to_account_id,
                amount_sen: amount.to_string(),
                memo: transfer_memo.into(),
                entry_id,
                status: TransferStatus::Posted,
            };
            cash_bank::insert_transfer(self.tx, self.audit, &transfer, amount)?;
            Ok(transfer)
        })
    }

    pub fn void_transfer(&self, id: &str, on_date: &str) -> Result<(), FinanceError> {
        self.atomically(|| {
            // Locked, then read in a new statement, so a second void sees the first.
            cash_bank::lock_transfer(self.tx, id)?;
            let transfer = cash_bank::transfer(self.tx, id)?
                .ok_or(FinanceError::NotFound("error.finance.transferMissing"))?;
            if transfer.status != TransferStatus::Posted {
                return Err(FinanceError::Rule("error.finance.transferNotPosted"));
            }
            self.reverse_document(TRANSFER, id, on_date)?;
            Ok(cash_bank::void_transfer(self.tx, self.audit, id)?)
        })
    }

    pub fn statement(&self, id: &str, dates: &DateRange) -> Result<StatementDto, FinanceError> {
        date_range(dates)?;
        let account = self.account(id)?;
        if !account.cash_bank {
            return Err(invalid("accountId", "error.finance.cashAccountRequired"));
        }
        Ok(cash_bank::statement(self.tx, account, dates)?)
    }
}
