/**
 * The backend's messages. Rust sends a key from this catalog and the values
 * of its `{slot}`s (`MessageDto`, shown by `describe`); a slot may hold
 * another message or a label below, translated in turn. A new message in
 * Rust needs its key here (and in `id/errors.ts`, which TypeScript checks);
 * Rust's own English text is only for logs.
 */
export const errors = {
  "error.dataset.needServer": "Connect to the server to make new codes.",
  "error.dataset.numberRangeTaken":
    "Part of this number range is already issued. Choose a different prefix or starting number.",
  "error.studio.changedDuringCheckIn":
    "The project changed during check-in. Check in again to share the latest version.",
  "error.studio.projectQueuePending":
    "Studio is still holding this project. Finish syncing its queued changes before releasing it.",
  "error.studio.wristbandSyncInFlight":
    "Let this wristband finish syncing, then try again.",
  "error.studio.publishPending":
    "Reconnect the original output folder so Studio can finish publishing this project's files.",
  "error.studio.returnMustRetry":
    "Retry this return to confirm what happened to the sheets before releasing the project.",
  "error.studio.productionReportMustRetry":
    "Retry this production report to record the sheets used by the published PDF.",
  "error.studio.publicationPending":
    "Finish publishing the pending Generate output before replacing or deleting its project data.",
  "error.studio.reservationFactsPending":
    "Sync the wristband’s print history before restoring an older copy or unlocking its dataset.",
  "error.studio.deletePending":
    "Resolve the queued deletion in Sync before restoring or replacing this project.",
  "error.studio.deleteProofRequired":
    "Project deletion requires its originating confirmation in Studio.",
  "error.studio.confirmLegacyReturn":
    "Check the original output. Retry to return sheets for an unpublished run. Discard this return if the PDF was published.",
  "error.studio.retirementInFlight":
    "Studio is waiting for the server to confirm a code retirement for this wristband. Try editing again when sync finishes.",
  "error.dataset.codesExhausted":
    "Could not draw enough unique codes. Use a longer code or a different prefix.",
  "error.generate.codeClash":
    "Generate is blocked because {count} codes are already issued. Replace them on the Data page.",
  "error.reports.invalidDate": "Enter a valid date in YYYY-MM-DD format.",
  "error.reports.invalidRange":
    "The start date must be on or before the end date.",
  "error.finance.required": "Enter {field}.",
  "error.finance.invalidText": "Enter up to {max} characters for {field}.",
  "error.finance.label.memo": "memo",
  "error.finance.label.lineMemo": "line memo",
  "error.finance.invalidDate": "Enter a valid date in YYYY-MM-DD format.",
  "error.finance.invalidRange":
    "The start date must be on or before the end date.",
  "error.finance.invalidOffset": "The local time offset is invalid.",
  "error.finance.invalidMoney":
    "Enter a valid rupiah amount with up to two decimal places.",
  "error.finance.positiveAmount": "Enter an amount greater than zero.",
  "error.finance.moneyOverflow":
    "The amount exceeds the maximum supported value.",
  "error.finance.oneSide":
    "Enter a positive debit or a positive credit on each line.",
  "error.finance.unbalanced":
    "Posting requires at least two lines with equal debit and credit totals greater than zero.",
  "error.finance.invalidVat":
    "Enter a VAT rate from 0% to 100% with up to two decimal places.",
  "error.finance.duplicateCode":
    "Code “{code}” is already used by another account.",
  "error.finance.roleAccount":
    "System accounts must stay active and cannot be deleted.",
  "error.finance.roleAccountFixed":
    "A system account keeps its type, Cash & Bank setting and parent.",
  "error.finance.parentHasPostings":
    "An account with postings can't get sub-accounts. Move its balance to another account first.",
  "error.finance.reverseBeforeEntry":
    "The reversal date can't be before the entry date.",
  "error.finance.documentAccount":
    "This account is kept by documents (Inventory, goods receipts and bills); a manual entry can't post to it.",
  "error.finance.roleMissing": "The required system account is missing.",
  "error.finance.accountMissing": "Account not found.",
  "error.finance.accountInUse":
    "Accounts with journal postings or subaccounts cannot be deleted.",
  "error.finance.accountNotPostable":
    "Choose an active account without subaccounts.",
  "error.finance.cashAccountRequired":
    "Choose an active cash or bank account without subaccounts.",
  "error.finance.cashAssetOnly":
    "Only asset accounts can be marked as cash or bank.",
  "error.finance.typeInUse":
    "The type of an account with journal postings or subaccounts cannot change.",
  "error.finance.invalidParent":
    "Choose a top-level account of the same type as the parent.",
  "error.finance.bankCodesExhausted":
    "All bank account codes from 1-1201 to 1-1299 are in use.",
  "error.finance.chooseAccount": "Choose an account for each journal line.",
  "error.finance.sourcePosted": "This document already has a journal entry.",
  "error.finance.invalidSource":
    "The journal entry source or document ID is invalid.",
  "error.finance.entryMissing": "Journal entry not found.",
  "error.finance.entryLocked":
    "Only draft manual entries can be edited, posted, or deleted here.",
  "error.finance.entryCannotReverse":
    "Only a posted entry that has not been reversed can be reversed.",
  "error.finance.reverseAtSource":
    "Reverse this entry from its source document.",
  "error.finance.openingCounterpart":
    "The opening balance requires a separate opening equity account.",
  "error.finance.sameTransferAccount":
    "Choose different accounts for the transfer.",
  "error.finance.transferMissing": "Transfer not found.",
  "error.finance.transferNotPosted": "Only a posted transfer can be voided.",
  "error.finance.expenseMissing": "Expense not found.",
  "error.finance.expenseLocked":
    "Only draft expenses can be edited, posted, or deleted.",
  "error.finance.expenseNotPosted": "Only a posted expense can be voided.",
  "error.finance.expenseAccountRequired":
    "Choose an active expense account without subaccounts.",
  "error.finance.supplierRequired": "Choose an active supplier.",
  "error.finance.supplierInUse":
    "This supplier is used by {count} expense records.",
  "error.finance.storage":
    "Finance data could not be read or saved ({detail}).",
  // Labels Rust puts into the messages below.
  "error.label.name": "Name",
  "error.label.description": "Description",
  "error.label.category": "Category",
  "error.label.material": "material",
  "error.label.quantity": "Quantity",
  "error.label.securityCut": "Security cut",
  "error.label.status": "Status",
  "error.label.project": "Project",
  "error.label.wristband": "Wristband",
  "error.label.item": "Item",
  "error.label.note": "Note",
  "error.label.uom": "UOM",
  "error.label.specifications": "Specifications",
  "error.label.code": "Code",
  "error.label.partner": "Partner",
  "error.label.contactPerson": "Contact person",
  "error.label.phone": "Phone",
  "error.label.email": "Email",
  "error.label.address": "Address",
  "error.label.city": "City",
  "error.label.taxId": "Tax ID",
  "error.label.paymentTerms": "Payment terms",
  "error.label.notes": "Notes",
  "error.label.reference": "Reference",
  "error.label.minStock": "Minimum stock",
  "error.label.unitCost": "Unit cost",
  "error.label.counted": "Counted",
  "error.label.opname": "Stock opname",
  "error.inventory.unsupportedUom": "Choose a supported unit.",
  "error.label.lockedData": "data",
  "error.label.lockedQuantity": "quantity",
  "error.label.lockedSecurityCut": "security cut",
  "error.label.lockedArtwork": "artwork",
  "error.label.lockedCanvas": "canvas",

  // Shared
  "error.storage": "Storage error: {detail}",
  "error.database": "database error: {detail}",
  "error.offline": "Couldn't reach the server — try again",
  "error.fileIo": "A file couldn't be read or written: {detail}",
  "error.fileNotFound": "File not found",
  "error.fileNotFoundDetail": "File not found ({detail})",
  "error.fileNotSaved": "The file can't be saved ({detail}).",
  "error.folderNotFound": "Folder not found",
  "error.fileChanged":
    "The file changed since it was checked. Preview it again.",
  "error.fileNotInspected": "Check the file first, then import it.",
  "error.newerData":
    "This data was saved by a newer KEMXTRI Studio. Install the latest version.",
  "error.auth.signedOut": "Sign in to continue.",
  "error.auth.forbidden": "Your account cannot perform this action.",
  "error.rpc.unknown": "The server does not have this command.",
  "error.rpc.invalidArguments": "Check the information sent with this request.",
  "error.rpc.invalidIdempotencyKey":
    "Use a request key that is 1 to 100 characters long.",
  "error.rpc.idempotencyConflict":
    "This request key was already used for another command.",
  "error.rpc.timeout": "The server took too long. Try again.",
  "error.users.lastOwner": "The last Owner can't be demoted or disabled.",
  "error.users.emailTaken": "This email already belongs to an account.",
  "error.users.invalidEmail": "Enter a valid email address.",
  "error.users.invalidName": "Enter a name of up to 80 characters.",
  "error.users.notFound": "This user no longer exists.",
  "error.studio.connect": "The server did not answer. Try again.",
  "error.studio.updateRequired":
    "Update KEMXTRI Studio to keep working with the server.",
  "error.generate.offlineShort": "Connect to the server to take more stock",
  "error.studio.projectUnknown": "The server doesn't know this project yet.",
  "error.studio.runReturned":
    "These sheets were already returned. Generate again.",
  "error.conflict": "Someone else changed this. Reload to see their changes.",

  // Projects and wristbands
  "error.required": "{field} is required",
  "error.tooLong": "{field} must be at most {max} characters",
  "error.outOfRange": "{field} must be between {min} and {max}",
  "error.unknownValue": "{field} has an unknown value “{value}”",
  "error.notFound": "{entity} not found",
  "error.duplicateWristband":
    "A wristband named “{name}” already exists in this project",
  "error.notAProject": "This file is not a KEMXTRI project.",
  "error.newerProject": "This project is from a newer KEMXTRI Studio.",
  "error.importWhileGenerating": "Wait for Generate to finish, then import.",
  "error.projectOnPc": "{name} is already on this PC.",
  "error.wristbandsElsewhere":
    "This file's wristbands belong to another project on this PC.",

  // Inventory
  "error.inventory.duplicate": "“{name}” is already in {category}.",
  "error.inventory.duplicateCategory": "This category already exists.",
  "error.inventory.unknownCategory": "Choose an existing category.",
  "error.inventory.invalidParent": "Choose a main category as the parent.",
  "error.inventory.categoryHasChildren":
    "Remove the subcategories of “{name}” before deleting it.",
  "error.inventory.reservedCategory":
    "The Material category name is reserved for wristband materials.",
  "error.inventory.categoryInUse":
    "Move the items out of “{name}” before deleting the category.",
  "error.inventory.invalidStockQuantity": "Enter a quantity greater than zero.",
  "error.inventory.insufficientStock": "Only {available} in stock.",
  "error.inventory.receiptValueMismatch":
    "The stock value has changed and cannot be reversed at the original receipt value.",
  "error.inventory.stockOverflow":
    "This movement exceeds the maximum stock for this item.",
  "error.inventory.duplicateCode":
    "The code “{code}” is already used by another item.",
  "error.inventory.itemReserved":
    "{count} wristbands still to print reserve “{name}”, so its name, unit and Material category can't change and it can't be deleted.",
  "error.inventory.itemInUse":
    "{count} wristbands use “{name}”, so its name, unit and Material category can't change and it can't be deleted.",
  "error.inventory.shortStock":
    "{name}: {needed} sheets needed, {onHand} in stock. Record Stock in first.",
  "error.inventory.opnamePosted":
    "This stock opname is posted and can no longer change.",
  "error.inventory.wholeQuantity":
    "{field}: enter a whole number for this unit.",
  "error.inventory.decimalQuantity":
    "{field}: enter a number from 0 with up to 3 decimals.",
  "error.inventory.invalidMoney":
    "{field}: enter an amount from 0 with up to 2 decimals.",
  "error.inventory.itemInStock":
    "Record a stock-out for the remaining quantity of “{name}” before deleting it.",

  // Partners
  "error.partners.duplicateCode":
    "The code “{code}” is already used by another partner of this type.",
  "error.partners.invalidEmail":
    "{field} must have text on both sides of one @.",
  "error.partners.paymentTerms": "Enter a whole number from 0 to {max} days.",
  "error.partners.codeSequenceExhausted":
    "The next code would exceed {max} characters. Enter a code manually.",

  // Artwork
  "error.artwork.unsupported": "Choose a PDF, PNG or JPG file.",
  "error.artwork.unreadablePdf": "This file is not a readable PDF.",
  "error.artwork.encrypted":
    "Password-protected PDFs are not supported. Export the artwork without a password.",
  "error.artwork.unreadableImage":
    "This image can't be read. Save it again as a PNG or a standard JPG.",
  "error.artwork.rotatedImage":
    "This JPG is stored rotated or mirrored. Save it upright (without rotation) and choose it again.",
  "error.artwork.imageTooLarge":
    "This image has too many pixels. Save it smaller: 225 × 20 mm at 300 dpi is 2,657 × 236 px.",
  "error.artwork.tooLarge": "Artwork files can be at most 5 MB.",
  "error.artwork.pageCount":
    "Artwork must be a single-page PDF. This file has {count} pages.",
  "error.artwork.rotated":
    "Artwork pages must not be rotated. Export the artwork without page rotation.",
  "error.artwork.emptyPage": "This artwork has no size.",
  "error.artwork.needsFit":
    "Choose Fill or Fit: this artwork is not 225 × 20 mm.",
  "error.artwork.fileName": "The file name must be 1 to 255 characters.",
  "error.artwork.missing": "This wristband has no artwork.",
  "error.artwork.exact": "This artwork is already 225 × 20 mm.",
  "error.artwork.rotatedStored":
    "The artwork JPG is stored rotated or mirrored. Save it upright (without rotation) and choose it again.",

  // Data
  "error.data.locked":
    "This wristband is locked, so its {what} can't change. Unlock it first.",
  "error.data.empty": "This file is empty.",
  "error.data.fileRows": "A file can have at most 100,000 rows.",
  "error.data.fileColumns": "A file can have at most 50 columns.",
  "error.data.quantity": "A wristband can have 1 to 100,000 rows.",
  "error.data.quantityImported":
    "The quantity follows the imported data. Import a new file to change it.",
  "error.data.addToCreated":
    "Rows can be added only to imported data. Raise the quantity to add created rows.",
  "error.data.width": "This file has {width} columns; the data has {expected}.",
  "error.data.header": "The file's columns don't match the data ({columns}).",
  "error.data.maxRows": "The data can have at most 100,000 rows.",
  "error.data.rowsMissing": "Rows {first} to {last} are not in the data.",
  "error.data.extension": "Choose an XLSX, XLS, ODS, CSV or TXT file.",
  "error.data.fileTooLarge": "This file is larger than 20 MB.",
  "error.data.notUtf8": "Save the CSV as UTF-8 and try again.",
  "error.data.unreadable": "This file can't be read.",
  "error.data.noColumns": "Add at least one column.",
  "error.data.columnName": "Give each column a name.",
  "error.data.columnNameLong": "Column names can be at most 40 characters.",
  "error.data.columnNamesUnique": "Column names must be unique.",
  "error.data.tooManyColumns": "At most 20 columns.",
  "error.data.prefix": "A prefix has at most 4 letters or digits.",
  "error.data.hexLength": "Use 4 to 10 hexadecimal characters.",
  "error.data.digits": "Use 1 to 6 digits.",
  "error.data.firstNumber": "The first number must be 0 to 999,999.",
  "error.data.needDigits": "Numbers up to {last} need {needed} digits.",
  "error.data.uniqueCodes":
    "This format can't make {rows} unique codes. Use more hexadecimal characters.",
  "error.data.staticText":
    "Static text uses 1 to 40 letters, digits and spaces.",
  "error.data.importedColumns": "Imported columns come from a file.",
  "error.data.alreadyHasData": "This wristband already has data.",
  "error.data.changed": "The data changed. Reopen Edit Data and try again.",

  // Canvas
  "error.canvas.maxElements": "A layout can have at most {max} elements.",
  "error.canvas.id": "Element {n}: the id is missing or repeated.",
  "error.canvas.group": "Element {n}: the group id is invalid.",
  "error.canvas.source": "Element {n}: choose a source column.",
  "error.canvas.qrSize": "Element {n}: QR codes must be {min} to {max} mm.",
  "error.canvas.box":
    "Element {n}: the box must be {minWidth} to {maxWidth} mm wide and {minHeight} to {maxHeight} mm high.",
  "error.canvas.textSize": "Element {n}: text size must be {min} to {max} pt.",
  "error.canvas.rotation": "Element {n}: rotation must be 0 to 359°.",
  "error.canvas.colors": "Element {n}: colors are 0 to 100%.",
  "error.canvas.position":
    "Element {n}: the position is too far off the wristband.",
  "error.canvas.panel":
    "Element {n}: the panel must be {minWidth} to {maxWidth} mm wide and {minHeight} to {maxHeight} mm high.",
  "error.canvas.columnMissing": "Element {n}: “{column}” is not in the data.",
  "error.canvas.element": "Element {n}: {problem}",
  "error.canvas.rowMissing": "Row {row} is not in the data.",
  "error.canvas.row": "Row {row}: {problem}",
  "error.canvas.emptyValue": "Empty value.",
  "error.canvas.fontCharacter": "“{char}” can't be printed in this font.",
  "error.canvas.qrTooSmall": "Doesn't fit a QR code of this size.",
  "error.canvas.tooWide": "Wider than the box.",
  "error.canvas.previewFailed": "Preview failed: {reason}.",
  "error.canvas.checkFailed": "Checking failed: {reason}.",
  "error.canvas.measureFailed": "Measuring failed: {reason}.",

  // The print engine (inside the messages above)
  "error.engine.unreadablePdf": "the file is not a readable PDF",
  "error.engine.encrypted": "the PDF is password-protected",
  "error.engine.noPages": "the PDF has no pages",
  "error.engine.tooManyPages": "the PDF has more than one page",
  "error.engine.rotatedPdf": "the PDF page is rotated",
  "error.engine.artworkTooLarge": "the artwork file is larger than 5 MB",
  "error.canvas.valueTooLong": "Element {n}: the value is too long.",
  "error.engine.emptyText": "the text is empty",
  "error.engine.character": "the character “{char}” cannot be printed",
  "error.engine.qrTooLong": "the text is too long for a QR code",
  "error.engine.unsupported": "the file is not a PDF, PNG or JPEG",
  "error.engine.image": "the image can't be read: {detail}",
  "error.engine.rotatedImage": "the JPEG is stored rotated or mirrored",
  "error.engine.imageTooLarge": "the image has too many pixels",
  "error.engine.pdfWrite": "PDF writing failed: {detail}",
  "error.engine.render": "rendering failed: {detail}",

  // Generate
  "error.generate.notReady":
    "Add artwork, data and at least one canvas element first.",
  "error.generate.hasProblems": "Fix the problems in the Preview first.",
  "error.generate.cancelled": "Generation cancelled.",
  "error.generate.notPrinted":
    "Reprints need the wristband locked from its last Generate.",
  "error.generate.running": "A generation is already running.",
  "error.generate.noNewRows": "There are no new rows to generate.",
  "error.generate.failed": "Generation failed: {reason}.",
  "error.generate.sheetRange": "Choose sheets from 1 to {printed}.",
  "error.generate.emptySheet": "Generation failed: sheet {sheet} has no rows.",
  "error.generate.sheetMissing": "Sheet {sheet} is not in the output.",
  "error.generate.range": "A run needs at least one row and one sheet.",
  "error.generate.fileExists": "{file} already exists.",
  "error.generate.cantWrite": "Couldn't write {path}: {detail}",
  "error.generate.filesExist": "{first} and {second} already exist.",

  // Sales
  "error.label.salesDocument": "sales document",
  "error.label.bankDetails": "Bank details",
  "error.label.invoiceFooter": "Invoice footer",
  "error.sales.activeCustomer": "Choose an active customer.",
  "error.sales.existingProject": "Choose an existing Studio project.",
  "error.sales.wristbandProject":
    "Choose a wristband from the selected project.",
  "error.sales.sourceRequired":
    "Create this document from its source document.",
  "error.sales.invalidSource":
    "This action is unavailable for this type of document.",
  "error.sales.sourceCustomer":
    "This document must keep the customer from its source document.",
  "error.sales.customerInUse":
    "{name} is linked to {count} sales document(s) and cannot be deleted.",
  "error.sales.wrongStatus":
    "{number} has status {status} and cannot be changed by this action.",
  "error.sales.overQuantity":
    "The quantity for “{line}” exceeds the remaining quantity.",
  "error.sales.overPayment":
    "The amount exceeds the outstanding balance of Rp {outstanding}.",
  "error.sales.alreadyOrdered": "This quotation already has a sales order.",
  "error.sales.money":
    "Enter an amount from Rp 0 to Rp 10 trillion with up to two decimal places.",
  "error.sales.totalTooLarge": "The total may not exceed Rp 10 trillion.",
  "error.sales.quantity": "Enter a whole quantity from 1 to 1,000,000.",
  "error.sales.rate":
    "Enter a percentage from 0 to 100 with up to two decimal places.",
  "error.sales.date": "Enter a valid date.",
  "error.sales.dateBeforeDocument":
    "This date can't be before the document date.",
  "error.sales.invalidText":
    "{field} contains a character that can't be saved.",
  "error.sales.linesRequired":
    "Add at least one line with a quantity before continuing.",
  "error.sales.orderHasProgress":
    "Void the deliveries and invoices before cancelling this order.",
  "error.sales.noRemainingQuantity":
    "There is no remaining quantity for this document.",
  "error.sales.invalidOrderLine": "The line must belong to the source order.",
  "error.sales.duplicateOrderLine":
    "An order line can only be included once per document.",
  "error.sales.invoiceHasPayments":
    "Void the recorded payments before voiding this invoice.",
  "error.sales.positivePayment": "Enter a payment amount greater than zero.",
  "error.sales.status.draft": "Draft",
  "error.sales.status.sent": "Sent",
  "error.sales.status.accepted": "Accepted",
  "error.sales.status.rejected": "Rejected",
  "error.sales.status.confirmed": "Confirmed",
  "error.sales.status.closed": "Closed",
  "error.sales.status.cancelled": "Cancelled",
  "error.sales.status.delivered": "Delivered",
  "error.sales.status.issued": "Issued",
  "error.sales.status.recorded": "Recorded",
  "error.sales.status.void": "Void",

  // Backups
  "error.backup.notABackup": "This file is not a KEMXTRI backup.",
  "error.backup.newer": "This backup is from a newer KEMXTRI Studio.",
  "error.backup.whileGenerating": "Wait for Generate to finish, then restore.",
  "error.backup.cantOpen": "Couldn't open the file: {detail}",

  // Purchasing
  "error.label.purchasing.invoiceNumber": "Supplier invoice number",
  "error.purchasing.notFound": "Purchasing document not found.",
  "error.purchasing.activeSupplier": "Choose an active supplier.",
  "error.purchasing.dueBeforeDate":
    "The due date can't be before the bill date.",
  "error.purchasing.itemRequired": "Choose an Inventory item.",
  "error.purchasing.itemUnitChanged":
    "The unit of measure for “{name}” has changed since it was added to the purchase order.",
  "error.purchasing.amountOverflow":
    "The document amount exceeds the supported limit.",
  "error.purchasing.invalidDate": "Enter a valid calendar date.",
  "error.purchasing.invalidMoney":
    "Enter a non-negative Rupiah amount with up to two decimal places.",
  "error.purchasing.invalidRate":
    "Enter a percentage from 0 to 100 with up to two decimal places.",
  "error.purchasing.decimalQuantity":
    "Enter a quantity up to {max} with up to three decimal places.",
  "error.purchasing.wholeQuantity":
    "Enter a whole quantity up to {max} for this unit.",
  "error.purchasing.invalidLine":
    "Choose each line once from the source purchase order.",
  "error.purchasing.linesRequired":
    "Add at least one line with a positive quantity.",
  "error.purchasing.draftRequired":
    "Only draft documents can be changed or deleted.",
  "error.purchasing.orderHasActivity":
    "Void the active receipts and bills before cancelling this purchase order.",
  "error.purchasing.orderNotSent":
    "This action requires a sent purchase order.",
  "error.purchasing.nothingToReceive":
    "All quantities on this purchase order have been received.",
  "error.purchasing.nothingToBill":
    "All quantities on this purchase order have been billed.",
  "error.purchasing.receiptNotReceived":
    "Only received goods receipts can be voided.",
  "error.purchasing.billNotPosted": "This action requires a posted bill.",
  "error.purchasing.billHasPayments":
    "Void the recorded payments before voiding this bill.",
  "error.purchasing.paymentNotRecorded":
    "Only recorded payments can be voided.",
  "error.purchasing.paymentLimit":
    "Enter an amount above zero and up to the outstanding balance of Rp {outstanding}.",
  "error.purchasing.quantityLimit":
    "This line has a remaining quantity of {available}.",
  "error.purchasing.stockUsed":
    "This receipt cannot be voided because only {available} remains in stock.",
  "error.purchasing.supplierInUse":
    "This supplier is used by {count} purchasing documents.",
  "error.purchasing.itemInUse":
    "This item is used by {count} purchasing documents.",
} as const
