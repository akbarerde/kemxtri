# Inventory and the Material select — design

## Intent

The user: "Pada saat ingin memilih Material, gunakan Select", then "Data bahan
berasal dari Inventory kategori Material (Art Paper, LMO Paper dan Tyvek®
Paper)". The wristband form picks its material from a list kept in one place,
the Inventory, instead of free text. The user answered "Lanjut" to the
proposal below, so its details are my calls.

## Decided

- Inventory is a list of items, each with a name and a category. Stock levels
  (on hand, in and out) are not part of this step.
- The Material category starts with Art Paper, LMO Paper and Tyvek® Paper
  (seeded by the module's first migration, so a fresh PC has them too).
- The wristband form's Material field is a Select of the Material items.

## My calls

- New module `kemxtri-inventory` (table `inventory_items`): name and category
  1–40 characters (the material limit of a wristband); a name is unique
  within its category, ignoring case. Items belong to the PC, not to a
  project: no portable tables, so project files don't carry them; backups do
  (the whole database).
- Category names are data, compared without case; "Material" is the one the
  wristband form reads (`MATERIAL_CATEGORY` in Rust and in the UI).
- A wristband stores the material's name, as before. Renaming or deleting an
  item leaves saved wristbands as they are; the Select then shows the old
  name marked "(not in Inventory)".
- With no materials at all, the form says so and links to Inventory.
- `list_materials` (materials already used by wristbands) is gone.
- Inventory page: category views with counts, a name filter, selection with
  bulk delete, Add/Edit dialog (category with suggestions from the categories
  in use).
