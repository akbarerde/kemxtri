export const prices = {
  "products.tier": { one: "From {count} piece", other: "From {count} pieces" },
  "products.tierPrice": "Price per piece",
  "products.minimum": {
    one: "Minimum order {count} piece",
    other: "Minimum order {count} pieces",
  },
  "products.addons": "Optional add-ons",
  "products.qr": "QR code",
  "products.number": "Sequential number",
  "products.each": "{price} per piece",
  "products.lead": {
    one: "Ready in {count} working day after approval and payment.",
    other: "Ready in {count} working days after approval and payment.",
  },
  "products.taxNote": "PPN of {rate}% is rounded down to whole Rupiah.",
  "products.taxOff": "PPN does not apply.",
  "products.calculator": "Price calculator",
  "products.requestReference": "Request reference {id}",
  "products.material": "Material",
  "products.quantity": "Quantity",
  "products.calculate": "Calculate price",
  "products.subtotal": "Subtotal",
  "products.tax": "PPN",
  "products.total": "Estimated total",
  "products.noShipping": "Shipping will be added at checkout.",
  "products.quoteRequired": "Contact KEMXTRI for a price at this quantity.",
  "error.organizer.unknownMaterial":
    "That material is no longer offered. Refresh the page and choose an available material.",
  "error.organizer.belowMinimum":
    "The minimum order for this material is {minimum} pieces.",
  "error.organizer.quantity": "Enter a quantity from 1 to 100,000.",
  "error.organizer.priceTable": "Prices are unavailable. Try again later.",
  "error.organizer.tooLarge": "This amount is too large to estimate online.",
  "error.organizer.invalidRequest":
    "Check the calculator fields and try again.",
  "error.organizer.requestTimeout":
    "The calculator took too long to respond. Try again.",
  "error.organizer.engineUnavailable":
    "The calculator is temporarily unavailable. Try again.",
} as const
