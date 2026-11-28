# Reports and automatic journal entries — design (outline)

Date: 2026-11-29 · Stage 6 of [2026-11-28-erp-skeleton-design.md](2026-11-28-erp-skeleton-design.md)
· **Starts only after Sales (stage 2), Purchasing (3) and Finance core (5)
are merged into master**; its implementation plan is written then, against
the real APIs.

## Intent

Close the loop: every money-moving document posts to the books by itself,
and the five reports read finished data.

## Part A — Automatic journal entries (Finance integration)

Posted through `Finance::post_entry` / `reverse_source` from the
composition root, in the same transaction as the document action, using
accounts by role:

| Event                                 | Entry                                                                                                              |
| ------------------------------------- | ------------------------------------------------------------------------------------------------------------------ |
| Sales invoice Issued                  | Dr Piutang Usaha (total) / Cr Penjualan (subtotal) + Cr PPN Keluaran (tax)                                         |
| Sales invoice Void                    | reversal                                                                                                           |
| Payment Received                      | Dr cash/bank chosen on the payment / Cr Piutang Usaha                                                              |
| Goods Receipt Received                | Dr Persediaan (net value) / Cr Utang Usaha — _or_ accrual via bill; decided with the user when the plan is written |
| Bill Posted                           | Dr Persediaan or GR clearing + Dr PPN Masukan / Cr Utang Usaha                                                     |
| Payment Made                          | Dr Utang Usaha / Cr cash/bank                                                                                      |
| Production (Generate consumes sheets) | Dr Harga Pokok Penjualan / Cr Persediaan at the movement's value                                                   |
| Opname difference                     | Dr/Cr Persediaan against a stock adjustment expense                                                                |

Payments (received and made) then need a cash/bank account field. Open
question for the user at that time: accrual of goods receipts (GR/IR
clearing account) versus posting only at the bill.

## Part B — Reports

Date range (default this month), print / save as PDF, EN/ID:

- **Sales Report:** by period, customer, project; quantity and amounts;
  open receivables and aging (0–30, 31–60, 61–90, > 90 days).
- **Purchasing Report:** by period, supplier, item; open payables and aging.
- **Stock Report:** per item on hand, reserved, available, value; movements
  in the period by kind; low-stock list.
- **Profit & Loss:** revenue, COGS, gross profit, expenses, net profit for
  the period, from posted journal lines.
- **Balance Sheet:** assets, liabilities, equity at a date, with current
  year profit; must balance.

## Constraints

As in the other stages (no test files, scratch data, applied migrations
never change, EN + ID, design tokens).
