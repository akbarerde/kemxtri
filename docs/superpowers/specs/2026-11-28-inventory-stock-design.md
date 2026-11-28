# Material stock — design

> **Superseded** by [2026-11-28-inventory-erp-design.md](2026-11-28-inventory-erp-design.md):
> materials are now stocked in sheets, wristbands reserve sheets and Generate
> consumes them. The allocation rules below no longer apply.

## Intent

Commit e0720fd (2026-11-28) built stock tracking on top of the Inventory
([2026-11-26-inventory-design.md](2026-11-26-inventory-design.md) had left it
out). This document records the rules as built, and the decisions the user
made in the audit that followed. For "Wristband deleted" and "Project import"
they picked the recommended options: "Kembalikan sisa belum cetak" and
"Ganti = hapus, impor tak terlacak".

## Decided

- **Stock and movements.** An item's stock on hand is the balance after its
  newest movement (`inventory_stock_movements`). Every change is a movement
  with its quantity, the resulting balance and a note. Stock never goes
  below zero: a change that would is refused, and nothing is saved.
- **Unit.** A wristband takes one unit of its material per wristband. The
  material is an item of the Material category or one of its subcategories.
- **Allocation.** `inventory_wristband_allocations` holds how many units each
  wristband has taken, and from which item. The wristband's save writes it in
  the same transaction (`Inventory::sync_wristband_stock`).
  - More wristbands (Edit, data import or append) take the difference.
  - Fewer wristbands return the difference, up to the allocation.
  - Another material returns the allocation to the old item and takes the
    whole quantity from the new one.
  - Notes read `Wristband · <name>`.
- **Untracked wristbands.** A wristband without an allocation is untracked:
  either it was made before stock tracking, or it came with a project import.
  Only a later growth takes stock (the growth alone), and the allocation then
  covers the wristband's last rows. If its material isn't in Inventory, a
  growth asks for an Inventory material first.
- **Deleting.** Deleting a wristband, or its project, ends the allocation
  (`Inventory::release_wristband_stock`). The wristbands not yet printed go
  back to stock as one "in" movement. "Printed" means the rows of the last
  Generate: the newest All rows run and the New rows only runs after it (the
  same rows a reprint uses), counted inside the allocation's rows. The
  printed ones count as used. Earlier movements stay.
- **Project import.** Replacing a project counts as deleting its wristbands
  here: they release their stock first, as above. Project files carry no
  stock, so the file's wristbands start untracked. A file from another PC
  doesn't take this PC's stock for work that may have been printed there.
- **Not tracked.** Reprints, spoilage and test prints don't change stock;
  record them with Stock out.
- **Deleting an item.** Allowed when its stock is zero and no wristband has an
  allocation from it.

## Schema repair

A development build applied inventory step 3 to the real database before the
step gained `inventory_wristband_allocations`. That database had every step
up to 8, but no allocations table, so any stock change failed there. Applied
steps never change, so step 9 creates the table and its index with
`IF NOT EXISTS`. On every other database it does nothing.

## Export runs of deleted wristbands

Since 136cd8f, deleting a wristband or project also removes its export runs,
so History and the dashboard only count existing work. Older data can still
hold runs of wristbands deleted before that: an old database, or a restore of
an older backup. `cascade::remove_orphan_runs` removes them through the
modules' APIs. It runs at startup and on the backup being restored. It
replaces a raw `DELETE` that the dashboard used to run on every load.
