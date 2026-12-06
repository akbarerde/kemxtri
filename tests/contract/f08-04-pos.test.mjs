import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { test } from "node:test"

const fixture = JSON.parse(
  readFileSync(new URL("fixtures/f08-04-pos.json", import.meta.url), "utf8")
)
const { sales, returns, captures, refunds, report, sessions } = fixture

function uniqueConfirmations(events, id) {
  const confirmed = new Map()
  for (const event of events) {
    assert.equal(event.status, "SUCCEEDED")
    assert.equal(event.business_id, fixture.business_id)
    assert.equal(event.channel_code, fixture.channel_code)
    assert.equal(event.currency, fixture.currency)
    if (confirmed.has(event[id]))
      assert.deepEqual(confirmed.get(event[id]), event)
    confirmed.set(event[id], event)
  }
  return confirmed
}

function reconcile(reportRows, pendingReference) {
  const byReference = new Map(reportRows.map((row) => [row.Reference, row]))
  assert.equal(
    byReference.size,
    reportRows.length,
    "duplicate report reference"
  )
  assert.equal(
    new Set(reportRows.map((row) => row["Transaction ID"])).size,
    reportRows.length
  )
  const totals = { pagi: 0, sore: 0 }

  for (const entry of [...sales, ...returns]) {
    const pending = entry.reference_id === pendingReference
    const row = byReference.get(entry.reference_id)
    if (pending && row === undefined) continue
    assert.ok(row, `missing report reference ${entry.reference_id}`)
    assert.equal(row.Currency, fixture.currency)
    assert.equal(row.Amount, entry.amount, `amount for ${entry.reference_id}`)
    assert.equal(row.Status, pending ? "PENDING" : "SUCCESSFUL")
    if (entry.refund_id) {
      assert.equal(row.Type, "REFUND")
      assert.equal(row["Debit/Credit"], "DEBIT")
      assert.equal(row["Refund ID"], entry.refund_id)
      assert.equal(
        row["Parent Payment ID"],
        entry.payment_id,
        `parent payment for ${entry.reference_id}`
      )
      if (!pending) totals[entry.session] -= row.Amount
    } else {
      assert.equal(row.Type, "PAYMENT")
      assert.equal(row["Debit/Credit"], "CREDIT")
      assert.equal(row["Payment ID"], entry.payment_id)
      totals[entry.session] += row.Amount
    }
    byReference.delete(entry.reference_id)
  }
  assert.deepEqual([...byReference.keys()], [], "unmatched report references")
  return totals
}

test("pending payment keeps the original request and replay matches one capture per sale", () => {
  const pending = fixture.capture_pending
  const sale = sales.find(
    (entry) => entry.reference_id === pending.reference_id
  )
  assert.equal(pending.status, "REQUIRES_ACTION")
  assert.equal(pending.pos_status, "AWAITING_CONFIRMATION")
  assert.equal(pending.payment_request_id, sale.payment_request_id)
  assert.equal(pending.request_amount, sale.amount)

  const confirmed = uniqueConfirmations(
    [...captures, structuredClone(captures[1])],
    "payment_id"
  )
  assert.equal(confirmed.size, sales.length)
  for (const sale of sales) {
    const capture = confirmed.get(sale.payment_id)
    assert.equal(capture.event, "payment.capture")
    assert.equal(capture.reference_id, sale.reference_id)
    assert.equal(capture.payment_request_id, sale.payment_request_id)
    assert.equal(capture.amount, sale.amount)
    assert.ok(
      Date.parse(capture.confirmed_at) <
        Date.parse(sessions[sale.session].closed_at)
    )
    assert.equal(
      sale.lines.reduce(
        (sum, line) => sum + line.units * line.paid_per_unit,
        0
      ),
      sale.amount
    )
  }
})

test("full and repeated partial refunds match original lines and replay once per refund ID", () => {
  const lastReturn = returns.at(-1)
  const pending = fixture.refund_pending
  assert.equal(pending.status, "PENDING")
  for (const field of ["reference_id", "payment_id", "refund_id", "amount"]) {
    assert.equal(pending[field], lastReturn[field])
  }

  const confirmed = uniqueConfirmations(
    [...refunds, structuredClone(refunds.at(-1))],
    "refund_id"
  )
  assert.equal(confirmed.size, returns.length)
  const close = Date.parse(sessions.sore.closed_at)
  assert.ok(Date.parse(pending.observed_at) < close)
  assert.ok(
    Date.parse(confirmed.get(lastReturn.refund_id).confirmed_at) > close
  )

  for (const sale of sales) {
    const matching = returns.filter(
      (entry) => entry.payment_id === sale.payment_id
    )
    const remaining = new Map(sale.lines.map((line) => [line.id, line.units]))
    const isFull = sale.reference_id === "pos-penuh"
    assert.deepEqual(
      matching.map((entry) => entry.amount),
      isFull ? [34000] : [17000, 8000, 17000]
    )
    assert.deepEqual(
      matching.map((entry) => entry.lines.map((line) => line.id)),
      isFull ? [["minuman"]] : [["minuman"], ["camilan"], ["minuman"]]
    )

    for (const entry of matching) {
      assert.equal(sale.session, "pagi")
      assert.equal(entry.session, "sore")
      const refund = confirmed.get(entry.refund_id)
      assert.equal(refund.event, "refund.succeeded")
      assert.equal(refund.reference_id, entry.reference_id)
      assert.equal(refund.payment_id, sale.payment_id)
      assert.equal(refund.amount, entry.amount)
      if (entry !== lastReturn)
        assert.ok(Date.parse(refund.confirmed_at) < close)

      let amount = 0
      for (const line of entry.lines) {
        assert.ok(
          Number.isInteger(line.units) &&
            line.units > 0 &&
            line.units <= remaining.get(line.id)
        )
        const original = sale.lines.find((original) => original.id === line.id)
        assert.notEqual(
          original.paid_per_unit,
          fixture.menu_price_at_return[line.id]
        )
        amount += line.units * original.paid_per_unit
        remaining.set(line.id, remaining.get(line.id) - line.units)
      }
      assert.equal(entry.amount, amount)
    }
    assert.ok([...remaining.values()].every((units) => units === 0))
  }
})

test("report matches both cashier sessions even if the last refund clears after close", () => {
  const pendingRef = fixture.refund_pending.reference_id
  const beforeClose = report.filter((row) => row.Reference !== pendingRef)
  const pendingRow = {
    ...report.find((row) => row.Reference === pendingRef),
    Status: "PENDING",
  }
  assert.deepEqual(reconcile(beforeClose, pendingRef), {
    pagi: 76000,
    sore: -59000,
  })
  assert.deepEqual(reconcile([...beforeClose, pendingRow], pendingRef), {
    pagi: 76000,
    sore: -59000,
  })
  assert.deepEqual(reconcile(report), { pagi: 76000, sore: -76000 })
  for (const session of Object.values(sessions))
    assert.equal(session.cash_open, session.cash_close)
})

test("balanced totals cannot hide incorrect references, amounts or an incorrect source payment", () => {
  const wrongAmounts = structuredClone(report)
  wrongAmounts[3].Amount -= 1000
  wrongAmounts[4].Amount += 1000
  assert.throws(() => reconcile(wrongAmounts), /amount for retur-unit-1/)

  const wrongPayment = structuredClone(report)
  wrongPayment[3]["Parent Payment ID"] = sales[0].payment_id
  assert.throws(
    () => reconcile(wrongPayment),
    /parent payment for retur-unit-1/
  )

  const wrongReference = structuredClone(report)
  wrongReference[3].Reference = "retur-lain"
  assert.throws(
    () => reconcile(wrongReference),
    /missing report reference retur-unit-1/
  )

  assert.throws(
    () => reconcile([...report, report[3]]),
    /duplicate report reference/
  )
})
