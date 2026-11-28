/** The Help page. */
export const help = {
  "help.description":
    "How KEMXTRI Console turns artwork and data into print-ready wristband sheets.",
  "help.flow.title": "From project to print",
  "help.flow.description":
    "Each wristband goes through these steps once; its status shows how far it is.",
  "help.flow.project": "Project",
  "help.flow.projectText":
    "A project groups the wristbands of one event or client. Create one with New Project.",
  "help.flow.wristband": "Wristband",
  "help.flow.wristbandText":
    "Add Wristband: name, category, material (from the Inventory’s Material category) and quantity (1 to 100,000).",
  "help.flow.artwork": "Artwork",
  "help.flow.artworkText":
    "A PDF, PNG or JPG of at most 5 MB. Artwork of exactly 225 × 20 mm is placed as it is; other sizes are placed by Fill or Fit. Then choose the security cut side (the 25 mm closure end).",
  "help.flow.data": "Data",
  "help.flow.dataText":
    "Import an XLSX or CSV file, or Create Data with UID (random codes, never issued twice on this PC), Sequential Number and Static columns, added one by one; Edit changes created data until it is exported.",
  "help.flow.canvas": "Canvas",
  "help.flow.canvasText":
    "Add a Sequential Number (the number panel), a QR Code (the symbol and UID in one object) or a Static text, each from a data column. The QR Code starts at the reference position; text starts at 6 pt on a white background fitted to it. Place them as in CorelDRAW: zoom, snap, scale and rotate with the handles, group, undo.",
  "help.flow.preview": "Preview",
  "help.flow.previewText":
    "The canvas saves automatically. Use Preview at any time to check all rows. Scroll to zoom and drag to pan.",
  "help.flow.generate": "Generate",
  "help.flow.generateText":
    "Choose Generate… at the bottom of the Canvas tab (pending edits are saved first) or from the wristband’s row menu on its project page. Select several wristbands to generate them in turn. KEMXTRI writes the print-ready PDF and data file (XLSX or CSV) in the folder you choose, then locks the wristband so a reprint is identical.",
  "help.flow.openProjects": "Open Projects",
  "help.after.title": "After printing",
  "help.after.description":
    "A printed wristband is locked, so every reprint matches the first.",
  "help.after.newRows": "New rows only",
  "help.after.newRowsText":
    "Rows added while the wristband is locked print on new sheets, continuing the PAGE numbers.",
  "help.after.reprint": "Reprint sheets",
  "help.after.reprintText":
    "Read the PAGE number on a damaged sheet and reprint it from the Generate dialog, exactly as printed (PDF only).",
  "help.after.unlock": "Unlock",
  "help.after.unlockText":
    "Needed to change the artwork, data or canvas of a printed wristband. After that, prints start again with All rows.",
  "help.after.historyRegistry": "History & Registry",
  "help.after.historyRegistryText":
    "History lists every run; the Registry finds which wristband a UID belongs to.",
  "help.sheet.title": "The printed sheet",
  "help.sheet.size": "Sheet size",
  "help.sheet.sizeValue": "455 × 315 mm, landscape",
  "help.sheet.perSheet": "Wristbands per sheet",
  "help.sheet.perSheetValue": "30 of 225 × 20 mm",
  "help.sheet.layout": "Layout",
  "help.sheet.layoutValue": "Two columns of 15, left column first",
  "help.sheet.securityCut": "Security cut",
  "help.sheet.securityCutValue": "Faces the sheet center",
  "help.sheet.pageLabel": "Page label",
  "help.sheet.pageLabelValue":
    "“PAGE. n”; unused slots on the last sheet stay blank",
  "help.sheet.colors": "Colors",
  "help.sheet.colorsValue":
    "CMYK (Japan Color 2001 Coated), vector text and QR codes",
  "help.keys.title": "Canvas keys",
  "help.keys.select": "Select an element",
  "help.keys.click": "Click",
  "help.keys.move": "Move it",
  "help.keys.moveText":
    "Snaps to objects, the wristband and guides; hold Alt to place freely.",
  "help.keys.rotate": "Rotate it",
  "help.keys.rotateText":
    "Click a selected object again for the rotate arrows.",
  "help.keys.clickAgain": "Click again",
  "help.keys.undo": "Undo, redo",
  "help.keys.group": "Group, ungroup",
  "help.keys.zoom": "Zoom",
  "help.keys.zoomText": "At the pointer; Space+drag pans.",
  "help.keys.wheel": "Wheel",
  "help.keys.all": "Every shortcut",
  "help.keys.allText":
    "The keyboard button on the canvas toolbar lists them all.",
  "help.keys.drag": "Drag",
  "help.keys.nudgeSmall": "Nudge 0.1 mm",
  "help.keys.nudgeLarge": "Nudge 1 mm",
  "help.keys.arrow": "Arrow",
  "help.keys.remove": "Remove it",
  "help.keys.or": "or",
  "help.keys.unsaved": "Unsaved changes",
  "help.keys.unsavedText":
    "The app saves before you leave or close it and asks before discarding changes if saving fails.",
  "help.data.title": "Data & backups",
  "help.data.description": "Everything is stored on this PC.",
  "help.data.dataFolder": "Data folder",
  "help.data.dataFolderText": "The database and the artwork files.",
  "help.data.backupFolder": "Backup folder",
  "help.data.backupFolderText":
    "A backup is made once a day at start-up; the newest 14 are kept.",
  "help.data.oneProject": "One project",
  "help.data.oneProjectText":
    "Moves on its own as a .kemxtri file: Export… on the project page, Import… on the Projects page.",
  "help.data.logFile": "Log file",
  "help.data.logFileText": "Problems are written here.",
  "help.data.backupRestore": "Back up or restore",
  "help.data.backupRestoreText":
    "Make a backup now, or replace all data with one.",
  "help.data.openSettings": "Open Settings",
} as const
