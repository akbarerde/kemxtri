use super::{Finance, new_id};
use crate::{
    AccountDto, AccountInput, AccountRole, AccountType, FinanceError,
    domain::{default_normal, invalid, text},
    infrastructure::accounts,
};

pub struct AccountTotal {
    pub account: AccountDto,
    pub debit_sen: i64,
    pub credit_sen: i64,
}

impl Finance<'_> {
    pub fn list_accounts(&self) -> Result<Vec<AccountDto>, FinanceError> {
        Ok(accounts::list(self.conn)?)
    }

    /// Totals through an inclusive date, optionally starting at an inclusive date.
    pub fn account_totals(
        &self,
        from: Option<&str>,
        to: &str,
    ) -> Result<Vec<AccountTotal>, FinanceError> {
        Ok(accounts::totals(self.conn, from, to)?)
    }

    pub fn add_account(&self, input: AccountInput) -> Result<AccountDto, FinanceError> {
        self.atomically(|| self.write_account(&new_id(), input, None))
    }

    pub fn update_account(
        &self,
        id: &str,
        input: AccountInput,
    ) -> Result<AccountDto, FinanceError> {
        self.atomically(|| self.write_account(id, input, Some(self.account(id)?)))
    }

    pub fn set_account_active(&self, id: &str, active: bool) -> Result<AccountDto, FinanceError> {
        self.atomically(|| {
            let mut account = self.account(id)?;
            if !active && account.role.is_some() {
                return Err(FinanceError::Rule("error.finance.roleAccount"));
            }
            accounts::set_active(self.conn, id, active)?;
            account.active = active;
            account.balance_sen = accounts::balance(self.conn, &account)?;
            Ok(account)
        })
    }

    pub fn delete_account(&self, id: &str) -> Result<(), FinanceError> {
        self.atomically(|| {
            let account = self.account(id)?;
            if account.role.is_some() {
                return Err(FinanceError::Rule("error.finance.roleAccount"));
            }
            if account.has_children || account.has_postings {
                return Err(FinanceError::Rule("error.finance.accountInUse"));
            }
            Ok(accounts::delete(self.conn, id)?)
        })
    }

    pub fn add_bank_account(&self, name: &str) -> Result<AccountDto, FinanceError> {
        self.atomically(|| {
            let bank_id = self.account_for_role(AccountRole::Bank)?;
            for sequence in 1..=99 {
                let code = format!("1-12{sequence:02}");
                if accounts::id_by_code(self.conn, &code)?.is_none() {
                    return self.write_account(
                        &new_id(),
                        AccountInput {
                            code,
                            name: name.into(),
                            account_type: AccountType::Asset,
                            normal_balance: None,
                            parent_id: Some(bank_id),
                            cash_bank: true,
                        },
                        None,
                    );
                }
            }
            Err(FinanceError::Rule("error.finance.bankCodesExhausted"))
        })
    }

    pub fn account_for_role(&self, role: AccountRole) -> Result<String, FinanceError> {
        accounts::for_role(self.conn, role)?
            .ok_or(FinanceError::NotFound("error.finance.roleMissing"))
    }

    pub fn account_net_debits(&self, id: &str) -> Result<i128, FinanceError> {
        self.account(id)?;
        Ok(accounts::net_debits(self.conn, id)?)
    }

    pub(super) fn account(&self, id: &str) -> Result<AccountDto, FinanceError> {
        accounts::find(self.conn, id)?.ok_or(FinanceError::NotFound("error.finance.accountMissing"))
    }

    pub(super) fn postable_account(&self, id: &str) -> Result<AccountDto, FinanceError> {
        let account = self.account(id)?;
        if !account.active || account.has_children {
            return Err(invalid("accountId", "error.finance.accountNotPostable"));
        }
        Ok(account)
    }

    pub(super) fn cash_account(&self, id: &str) -> Result<AccountDto, FinanceError> {
        let account = self.postable_account(id)?;
        if !account.cash_bank {
            return Err(invalid("accountId", "error.finance.cashAccountRequired"));
        }
        Ok(account)
    }

    pub fn postable_cash_account(&self, id: &str) -> Result<String, FinanceError> {
        Ok(self.cash_account(id)?.id)
    }

    fn write_account(
        &self,
        id: &str,
        mut input: AccountInput,
        current: Option<AccountDto>,
    ) -> Result<AccountDto, FinanceError> {
        input.code = text(&input.code, "code", "error.label.code", 20, true)?.into();
        input.name = text(&input.name, "name", "error.label.name", 80, true)?.into();
        input
            .normal_balance
            .get_or_insert_with(|| default_normal(input.account_type));
        if input.cash_bank && input.account_type != AccountType::Asset {
            return Err(invalid("cashBank", "error.finance.cashAssetOnly"));
        }

        if let Some(current) = &current
            && (current.has_postings || current.has_children)
            && current.account_type != input.account_type
        {
            return Err(invalid("accountType", "error.finance.typeInUse"));
        }
        // Integrations post to system accounts by role: their type, Cash &
        // Bank flag and place in the chart stay as seeded.
        if let Some(current) = &current
            && current.role.is_some()
            && (current.account_type != input.account_type
                || current.cash_bank != input.cash_bank
                || current.parent_id != input.parent_id)
        {
            return Err(invalid("accountType", "error.finance.roleAccountFixed"));
        }

        if let Some(parent_id) = &input.parent_id {
            let parent = accounts::find(self.conn, parent_id)?;
            if current.as_ref().is_some_and(|row| row.has_children)
                || parent.as_ref().is_none_or(|row| {
                    row.id == id
                        || row.parent_id.is_some()
                        || row.account_type != input.account_type
                        // A parent can't be posted to, so a system account
                        // can't become one (Bank holds the bank accounts).
                        || row.role.is_some_and(|role| role != AccountRole::Bank)
                })
            {
                return Err(invalid("parentId", "error.finance.invalidParent"));
            }
            // Its balance would be stranded on an account nothing can post to.
            if parent.is_some_and(|row| row.has_postings && !row.has_children) {
                return Err(invalid("parentId", "error.finance.parentHasPostings"));
            }
        }

        if accounts::id_by_code(self.conn, &input.code.to_lowercase())?
            .is_some_and(|other| other != id)
        {
            return Err(FinanceError::DuplicateCode(input.code));
        }
        accounts::write(self.conn, id, &input)?;
        let mut account = self.account(id)?;
        account.balance_sen = accounts::balance(self.conn, &account)?;
        Ok(account)
    }
}
