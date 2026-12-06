import assert from "node:assert/strict"
import { test } from "node:test"
import { evaluate } from "./f06-10-evaluate.mjs"
import { syntheticTrace } from "./f06-10-fixture.mjs"

function moveSend(trace, index, sentUs) {
  const row = trace.attempts[index]
  if (row.displayedUs !== null) row.displayedUs += sentUs - row.sentUs
  row.sentUs = sentUs
  trace.dispatches[index].sentUs = sentUs
}

test("1425 per flow passes at the inclusive thresholds with 3000 sends", () => {
  const trace = syntheticTrace()
  trace.attempts.reverse()
  trace.coreCommits.reverse()
  trace.venueGrantOwners.reverse()
  assert.deepEqual(evaluate(trace), {
    source: "synthetic",
    profile: {
      minutes: 30,
      sendsPerFlowPerMinute: 50,
      intervalSeconds: 12,
      sendsPerFlowPerInterval: 10,
      maxDispatchGapUs: 3_600_000,
    },
    target: 1_425,
    loket: {
      total: 1_500,
      onTime: 1_425,
      late: 75,
      timeout: 0,
      notDisplayed: 0,
      limitUs: 2_000_000,
    },
    gate: {
      total: 1_500,
      onTime: 1_425,
      late: 0,
      timeout: 40,
      notDisplayed: 35,
      limitUs: 1_000_000,
    },
    reconciledJourneys: 1_500,
    passed: true,
  })
})

for (const flow of ["loket", "gate"]) {
  test(`1424 on time in ${flow} fails even if the other flow passes`, () => {
    const trace = syntheticTrace()
    const row = trace.attempts.find(
      (row) => row.flow === flow && row.participant === 76
    )
    row.displayedUs++
    const report = evaluate(trace)
    assert.equal(report[flow].onTime, 1_424)
    assert.equal(report.reconciledJourneys, 1_500)
    assert.equal(report.passed, false)
  })
}

test("timeout at the counter counts against latency and prevents a verified handoff", () => {
  const trace = syntheticTrace()
  Object.assign(trace.attempts[0], { displayedUs: null, outcome: "timeout" })
  const report = evaluate(trace)
  assert.equal(report.loket.timeout, 1)
  assert.equal(report.loket.total, 1_500)
  assert.equal(report.reconciledJourneys, 1_499)
  assert.equal(report.passed, false)
})

test("all sends count only in the minute in which they were made", () => {
  const trace = syntheticTrace()
  moveSend(trace, 0, 60_000_000)
  assert.throws(() => evaluate(trace), /loket: minute 1 has 49 sends/)
})

test("the dispatch ranges must overlap inside each 12-second interval", () => {
  const trace = syntheticTrace()
  for (const [index, row] of trace.attempts.slice(0, 20).entries()) {
    moveSend(
      trace,
      index,
      row.participant * 100_000 + (row.flow === "gate" ? 8_000_000 : 0)
    )
  }
  assert.throws(() => evaluate(trace), /interval 1: flows did not overlap/)
})

test("outlying sends cannot disguise two separate bulk bursts in a minute", () => {
  const trace = syntheticTrace()
  for (let slot = 0; slot < 50; slot++) {
    moveSend(trace, slot * 2, slot === 49 ? 56_000_000 : slot * 100_000)
    moveSend(
      trace,
      slot * 2 + 1,
      slot === 49 ? 59_000_000 : 30_000_000 + slot * 100_000
    )
  }
  assert.throws(() => evaluate(trace), /interval 1: expected 10 sends per flow/)
})

test("outlying sends cannot disguise alternating bursts inside the 12-second intervals", () => {
  const trace = syntheticTrace()
  for (let slot = 0; slot < 10; slot++) {
    moveSend(trace, slot * 2, slot === 9 ? 6_000_000 : slot * 1_000)
    moveSend(
      trace,
      slot * 2 + 1,
      slot === 0 ? 3_000_000 : 9_000_000 + slot * 1_000
    )
  }
  assert.throws(
    () => evaluate(trace),
    /loket: dispatch gap.*exceeds 3600000 us/
  )
})

test("the maximum dispatch gap is inclusive, including the end of the run", () => {
  const trace = syntheticTrace()
  const lastLoket = trace.attempts.length - 2
  moveSend(trace, lastLoket, 1_800_000_000 - 3_600_000)
  assert.equal(evaluate(trace).passed, true)
  moveSend(trace, lastLoket, trace.attempts[lastLoket].sentUs - 1)
  assert.throws(() => evaluate(trace), /loket: dispatch gap after 1500 sends/)
})

for (const [name, change, error] of [
  ["missing send", (trace) => trace.attempts.pop(), /expected 3000 attempts/],
  [
    "duplicate send",
    (trace) => {
      trace.attempts[1].operationRef = trace.attempts[0].operationRef
    },
    /duplicate operation/,
  ],
  [
    "duplicate participant",
    (trace) => {
      trace.attempts[2].participant = 1
    },
    /repeated participant/,
  ],
  [
    "different Activity",
    (trace) => {
      trace.attempts[0].activityRef = "other"
    },
    /wrong Activity/,
  ],
  [
    "unknown flow",
    (trace) => {
      trace.attempts[0].flow = ["loket"]
    },
    /unknown flow/,
  ],
  [
    "absent outcome",
    (trace) => {
      delete trace.attempts[1].outcome
    },
    /inconsistent outcome/,
  ],
  [
    "absent display time",
    (trace) => {
      delete trace.attempts[0].displayedUs
    },
    /invalid display time/,
  ],
  [
    "display before send",
    (trace) => {
      trace.attempts[1].displayedUs = 0
      trace.attempts[1].outcome = "displayed"
    },
    /invalid display time/,
  ],
  [
    "send at minute 31",
    (trace) => {
      trace.attempts[0].sentUs = 1_800_000_000
    },
    /outside dispatch window/,
  ],
  [
    "truncated capture",
    (trace) => {
      trace.captureUntilUs--
    },
    /capture ended/,
  ],
  [
    "truncated device capture",
    (trace) => {
      trace.captures[0].endUs--
    },
    /continuous capture/,
  ],
  [
    "late start of a device capture",
    (trace) => {
      trace.captures[0].startUs++
    },
    /continuous capture/,
  ],
  [
    "missing capture for a device with an unseen result",
    (trace) => {
      trace.source = "device"
      trace.attempts[81].deviceRef = "unrecorded-gate"
      trace.dispatches[81].deviceRef = "unrecorded-gate"
    },
    /missing device capture/,
  ],
  [
    "lost independent dispatch record",
    (trace) => trace.dispatches.pop(),
    /missing independent dispatch/,
  ],
  [
    "duplicate independent dispatch record",
    (trace) => {
      trace.dispatches[0] = trace.dispatches[1]
    },
    /duplicate or unmatched device attempt/,
  ],
  [
    "different device in independent dispatch record",
    (trace) => {
      trace.dispatches[0].deviceRef = trace.dispatches[1].deviceRef
    },
    /unmatched device attempt/,
  ],
  [
    "reused ticket on the roster",
    (trace) => {
      trace.tickets[1] = trace.tickets[0]
    },
    /distinct tickets/,
  ],
  [
    "absent Core export",
    (trace) => {
      delete trace.coreCommits
    },
    /missing Core reconciliation export/,
  ],
  [
    "duplicate Core record",
    (trace) => trace.coreCommits.push(trace.coreCommits[0]),
    /duplicate operation, wristband or binding/,
  ],
  [
    "unmatched Core record",
    (trace) => {
      trace.coreCommits[0].operationRef = "other"
    },
    /unmatched attempt/,
  ],
  [
    "reused ticket in Core",
    (trace) => {
      trace.coreCommits[2].ticketRef = trace.coreCommits[0].ticketRef
    },
    /ticket does not match participant roster/,
  ],
  [
    "gate transaction without venue grant consumption",
    (trace) => {
      trace.coreCommits[1].venueGrantConsumed = false
    },
    /missing or duplicate venue grant/,
  ],
  [
    "gate transaction with a reused venue grant",
    (trace) => {
      trace.coreCommits[3].venueGrantRef = trace.coreCommits[1].venueGrantRef
    },
    /missing or duplicate venue grant/,
  ],
  [
    "missing independent venue grant ownership export",
    (trace) => {
      delete trace.venueGrantOwners
    },
    /expected venue grant ownership/,
  ],
  [
    "foreign venue grant in ownership export",
    (trace) => {
      trace.venueGrantOwners[0].activityRef = "other"
    },
    /foreign or duplicate grant or ticket/,
  ],
  [
    "zone grant in venue ownership export",
    (trace) => {
      trace.venueGrantOwners[0].scope = "zone"
    },
    /foreign or duplicate grant or ticket/,
  ],
  [
    "Core commit without binding reference",
    (trace) => {
      delete trace.coreCommits[0].bindingRef
    },
    /missing binding/,
  ],
  [
    "Core commit without order",
    (trace) => {
      delete trace.coreCommits[0].commitOrder
    },
    /missing or duplicate Core commit order/,
  ],
]) {
  test(`rejects ${name}`, () => {
    const trace = syntheticTrace()
    change(trace)
    assert.throws(() => evaluate(trace), error)
  })
}

test("missing persisted check-in fails acceptance even though latency passes", () => {
  const trace = syntheticTrace()
  trace.coreCommits.pop()
  const report = evaluate(trace)
  assert.equal(report.gate.onTime, 1_425)
  assert.equal(report.reconciledJourneys, 1_499)
  assert.equal(report.passed, false)
})

test("even distinct and consumed venue grants must belong to the check-in tickets", () => {
  const trace = syntheticTrace()
  const gateCommits = trace.coreCommits.filter((row) => row.flow === "gate")
  const grants = gateCommits.map((row) => row.venueGrantRef)
  gateCommits.forEach((row, index) => {
    row.venueGrantRef = grants[(index + 1) % grants.length]
  })
  assert.throws(
    () => evaluate(trace),
    /consumed venue grant does not belong to the check-in ticket/
  )
})

test("a gate send must follow the counter display strictly", () => {
  const trace = syntheticTrace()
  const exchangeDisplayedUs = trace.attempts[0].displayedUs
  moveSend(trace, 1, exchangeDisplayedUs)
  const report = evaluate(trace)
  assert.equal(report.reconciledJourneys, 1_499)
  assert.equal(report.passed, false)

  moveSend(trace, 1, exchangeDisplayedUs + 1)
  assert.equal(evaluate(trace).passed, true)
})

test("mismatched wristband or binding and reversed handoff or commit order fail reconciliation", () => {
  const trace = syntheticTrace()
  trace.coreCommits[1].wristbandRef = "another-band"
  moveSend(trace, 3, trace.attempts[2].displayedUs - 1)
  trace.coreCommits[5].bindingRef = "another-binding"
  const exchange = trace.coreCommits[6]
  const checkIn = trace.coreCommits[7]
  ;[exchange.commitOrder, checkIn.commitOrder] = [
    checkIn.commitOrder,
    exchange.commitOrder,
  ]
  const report = evaluate(trace)
  assert.equal(report.reconciledJourneys, 1_496)
  assert.equal(report.passed, false)
})
