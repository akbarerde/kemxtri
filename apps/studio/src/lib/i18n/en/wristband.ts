/** Wristbands: the form, the tables and the page. */
export const wristband = {
  "wristband.wristband": "Wristband",
  "wristband.project": "Project",
  "wristband.category": "Category",
  "wristband.material": "Material",
  "wristband.sheetsHint":
    "Needs {needed} sheets of {name} (30 wristbands to a sheet) · {available} available",
  "wristband.sheetsShort":
    "Needs {needed} sheets of {name}, only {available} available. Generate needs them in stock.",
  "wristband.notInSheets":
    "{name} isn't stocked in sheets, so Inventory doesn't follow this wristband.",
  "wristband.quantity": "Quantity",
  "wristband.qty": "Qty",
  "wristband.securityCut": "Security cut",
  "wristband.pcs": "{count} pcs",
  "wristband.status.in_progress": "In progress",
  "wristband.status.ready_to_export": "Ready to generate",
  "wristband.status.exported": "Generated",
  "wristband.codeClash": "Code clash",
  "wristband.tab.artwork": "Artwork",
  "wristband.tab.data": "Data",
  "wristband.tab.canvas": "Canvas",
  "wristband.canvasNeeds": "Add artwork and data first.",
  "wristband.next": "Next",
  "wristband.nextNeedsArtwork": "Add artwork to continue.",
  "wristband.addTitle": "Add wristband",
  "wristband.editTitle": "Edit wristband",
  "wristband.addDescription":
    "One design to print. The artwork and data come next.",
  "wristband.editDescription": "The details of this wristband.",
  "wristband.addAction": "Add Wristband",
  "wristband.namePlaceholder": "For example VIP Day 1",
  "wristband.descriptionPlaceholder":
    "Optional, for example the gate or the day",
  "wristband.categoryPlaceholder": "For example VVIP, Crew, GA",
  "wristband.materialPlaceholder": "Choose a material",
  "wristband.materialMissing": "{name} (not in Inventory)",
  "wristband.noMaterials":
    "No materials yet. Add them in Inventory, in the Material category.",
  "wristband.openInventory": "Open Inventory",
  "wristband.quantityPlaceholder": "For example 10,000",
  "wristband.suggestedCategories": "Suggested categories",
  "wristband.quantityFollowsData":
    "The quantity follows the imported data. Import a new file in the Data tab to change it.",
  "wristband.quantityEmpty": "Enter a quantity",
  "wristband.quantityFormat": "Enter a whole number, for example 10,000",
  "wristband.quantityRange": "Quantity must be between {min} and {max}",
  "wristband.emptyTitle": "No wristbands yet",
  "wristband.emptyDescription":
    "Add a wristband with its category, quantity and add-ons.",
  "wristband.generateBlockedHint":
    "Only wristbands that are ready can be generated.",
  "wristband.generatePartialHint":
    "Only ready wristbands in the selection will be generated.",
  "wristband.searchPlaceholder":
    "Search name, project, category or material…",
  "wristband.noSearchMatch": "No wristbands match your search.",
  "wristband.selectAllReady": "Select all {count} ready",
  "wristband.deleteMore": "and {count} more",
  "wristband.clearSearch": "Clear search",
  "wristband.noStatusMatch": "No wristbands with this status.",
  "wristband.deleteOne": "Delete wristband",
  "wristband.deleteMany": "Delete wristbands",
  "wristband.deleteManyQuestion":
    "Delete {count} wristbands? This cannot be undone.",
  "wristband.deletedOne": "Wristband “{name}” deleted",
  "wristband.deletedMany": "{count} wristbands deleted",
  "wristband.notFound": "Wristband not found",
  "wristband.notFoundDescription": "It may have been deleted.",
  "wristband.backToProject": "Back to project",
  "wristband.backToNamedProject": "Back to {name}",
} as const
