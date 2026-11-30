use kemxtri_postgres::expected_version;

use super::{Finance, new_id};
use crate::{
    AccountRole, AccountType, ExpenseDto, ExpenseInput, ExpenseStatus, ExpenseSupplier,
    FinanceError, PostingLine,
    domain::{EXPENSE, date, expense_amounts, invalid, positive, sen, text},
    infrastructure::{expenses, journal::NumberKind},
};

impl Finance<'_, '_> {
    pub fn list_expenses(&self) -> Result<Vec<ExpenseDto>, FinanceError> {
        Ok(expenses::list(self.tx)?)
    }

    pub fn get_expense(&self, id: &str) -> Result<ExpenseDto, FinanceError> {
        expenses::find(self.tx, id)?.ok_or(FinanceError::NotFound("error.finance.expenseMissing"))
    }

    pub fn create_expense(&self, on_date: &str) -> Result<ExpenseDto, FinanceError> {
        date(on_date)?;
        self.atomically(|| {
            let id = new_id();
            let number = NumberKind::Expense.next(self.tx, self.year()?)?;
            expenses::insert_draft(self.tx, self.audit, &id, &number, on_date)?;
            self.get_expense(&id)
        })
    }

    pub fn save_expense(
        &self,
        id: &str,
        mut input: ExpenseInput,
        supplier: Option<&ExpenseSupplier>,
    ) -> Result<(), FinanceError> {
        date(&input.date)?;
        let expected = expected_version(input.expected_version);
        let amount = sen(&input.amount_sen)?;
        expense_amounts(amount, input.vat_bp)?;
        input.reference = text(
            &input.reference,
            "reference",
            "error.label.reference",
            60,
            false,
        )?
        .into();
        input.notes = text(&input.notes, "notes", "error.label.notes", 500, false)?.into();
        self.atomically(|| {
            expenses::lock(self.tx, id)?;
            self.expense_draft(id)?;
            if let Some(account) = &input.expense_account_id {
                self.expense_account(account)?;
            }
            if let Some(account) = &input.paid_from_id {
                self.cash_account(account)?;
            }
            if !expenses::save_draft(self.tx, self.audit, id, &input, amount, supplier, expected)? {
                return Err(FinanceError::VersionConflict);
            }
            Ok(())
        })
    }

    pub fn delete_expense(&self, id: &str) -> Result<(), FinanceError> {
        self.atomically(|| {
            expenses::lock(self.tx, id)?;
            self.expense_draft(id)?;
            Ok(expenses::delete_draft(self.tx, self.audit, id)?)
        })
    }

    pub fn post_expense(&self, id: &str) -> Result<String, FinanceError> {
        self.atomically(|| {
            expenses::lock(self.tx, id)?;
            let expense = self.expense_draft(id)?;
            let amount = positive(sen(&expense.amount_sen)?)?;
            let (tax, total) = expense_amounts(amount, expense.vat_bp)?;
            let account = expense.expense_account_id.ok_or_else(|| {
                invalid("expenseAccountId", "error.finance.expenseAccountRequired")
            })?;
            let paid_from = expense
                .paid_from_id
                .ok_or_else(|| invalid("paidFromId", "error.finance.cashAccountRequired"))?;
            self.expense_account(&account)?;
            self.cash_account(&paid_from)?;
            let mut lines = vec![PostingLine::debit(account, amount)];
            if tax > 0 {
                lines.push(PostingLine::debit(
                    self.account_for_role(AccountRole::VatIn)?,
                    tax,
                ));
            }
            lines.push(PostingLine::credit(paid_from, total));
            let memo = format!("{} {}", expense.number, expense.reference);
            let entry_id = self.post_document(EXPENSE, id, &expense.date, &memo, &lines)?;
            expenses::set_status(self.tx, self.audit, id, ExpenseStatus::Posted, &entry_id)?;
            Ok(entry_id)
        })
    }

    pub fn void_expense(&self, id: &str, on_date: &str) -> Result<(), FinanceError> {
        self.atomically(|| {
            expenses::lock(self.tx, id)?;
            let expense = self.get_expense(id)?;
            let entry_id = expense
                .entry_id
                .filter(|_| expense.status == ExpenseStatus::Posted)
                .ok_or(FinanceError::Rule("error.finance.expenseNotPosted"))?;
            self.reverse_document(EXPENSE, id, on_date)?;
            Ok(expenses::set_status(
                self.tx,
                self.audit,
                id,
                ExpenseStatus::Void,
                &entry_id,
            )?)
        })
    }

    pub fn supplier_references(&self, id: &str) -> Result<u32, FinanceError> {
        Ok(expenses::supplier_references(self.tx, id)?)
    }

    fn expense_draft(&self, id: &str) -> Result<ExpenseDto, FinanceError> {
        let expense = self.get_expense(id)?;
        if expense.status != ExpenseStatus::Draft {
            return Err(FinanceError::Rule("error.finance.expenseLocked"));
        }
        Ok(expense)
    }

    fn expense_account(&self, id: &str) -> Result<(), FinanceError> {
        let account = self.postable_account(id)?;
        if account.account_type != AccountType::Expense {
            return Err(invalid(
                "expenseAccountId",
                "error.finance.expenseAccountRequired",
            ));
        }
        Ok(())
    }
}
