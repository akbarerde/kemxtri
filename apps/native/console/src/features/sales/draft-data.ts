import { inputNumber } from "@/features/inventory/format"
import type { T } from "@/lib/i18n"
import type {
  CustomerSnapshot,
  SalesDocumentDto_Serialize as SalesDocumentDto,
  SalesLineDto_Serialize as SalesLineDto,
  SalesLineInput_Deserialize as SalesLineInput,
  SalesOrderProgressDto_Serialize as SalesOrderProgressDto,
  WristbandSnapshot,
} from "@/lib/ipc/bindings"

import {
  lineSen,
  parsePrice,
  parseQuantity,
  parseRate,
  salesTotals,
} from "./amounts"

export interface EditableLine {
  id: string
  description: string
  quantity: string
  price: string
  discount: string
  wristband: WristbandSnapshot | null
  wristbandDeleted: boolean
}

export interface Draft {
  customer: CustomerSnapshot
  projectId: string
  date: string
  validUntil: string
  dueDate: string
  taxEnabled: boolean
  taxRate: string
  notes: string
  lines: Array<EditableLine>
  quantities: Partial<Record<string, string>>
}

export const isOrderChild = (kind: SalesDocumentDto["summary"]["kind"]) =>
  kind === "delivery" || kind === "invoice"

function editableLine(line: SalesLineDto, t: T): EditableLine {
  return {
    id: line.id,
    description: line.description,
    quantity: String(line.quantity),
    price: inputNumber(line.price, t),
    discount: inputNumber(line.discountBp / 100, t),
    wristband: line.wristband,
    wristbandDeleted: line.wristbandDeleted,
  }
}

export function initialDraft(document: SalesDocumentDto, t: T): Draft {
  const { date, customer, project, kind } = document.summary
  return {
    date,
    customer,
    projectId: project?.id ?? "",
    validUntil: document.validUntil ?? "",
    dueDate: document.dueDate ?? "",
    taxEnabled: document.taxRateBp !== null,
    taxRate: inputNumber((document.taxRateBp ?? 1100) / 100, t) || "0",
    notes: document.notes,
    lines: isOrderChild(kind)
      ? []
      : document.lines.map((line) => editableLine(line, t)),
    quantities: Object.fromEntries(
      document.lines.flatMap((line) =>
        line.orderLineId ? [[line.orderLineId, String(line.quantity)]] : []
      )
    ),
  }
}

export function newLine(): EditableLine {
  return {
    id: crypto.randomUUID(),
    description: "",
    quantity: "1",
    price: "",
    discount: "",
    wristband: null,
    wristbandDeleted: false,
  }
}

export function lineInput(line: EditableLine, t: T): SalesLineInput | null {
  const quantity = parseQuantity(line.quantity, t, false)
  const price = parsePrice(line.price, t)
  const discount = parseRate(line.discount, t)
  if (!quantity || price === null || discount === null) return null
  return {
    description: line.description.trim(),
    quantity,
    price,
    discountBp: discount,
    wristbandId: line.wristband?.id ?? null,
  }
}

export function availableQuantity(
  kind: "delivery" | "invoice",
  row: SalesOrderProgressDto
) {
  return (
    row.line.quantity - (kind === "delivery" ? row.delivered : row.invoiced)
  )
}

export function draftPreview(doc: SalesDocumentDto, draft: Draft, t: T) {
  const rate = draft.taxEnabled ? parseRate(draft.taxRate, t) : null
  if (draft.taxEnabled && rate === null) return null
  const amounts: Array<bigint> = []
  if (isOrderChild(doc.summary.kind)) {
    for (const { line } of doc.progress) {
      const quantity = parseQuantity(draft.quantities[line.id] ?? "", t, true)
      if (quantity === null) return null
      amounts.push(lineSen(quantity, line.price, line.discountBp))
    }
  } else {
    for (const line of draft.lines) {
      const input = lineInput(line, t)
      if (!input) return null
      amounts.push(lineSen(input.quantity, input.price, input.discountBp))
    }
  }
  return salesTotals(amounts, rate)
}
