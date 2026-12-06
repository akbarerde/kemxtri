import { readFileSync } from "node:fs"
import { pathToFileURL } from "node:url"

const limitsUs = { loket: 2_000_000, gate: 1_000_000 }
const minutes = 30
const minuteUs = 60_000_000
const perMinute = 50
const intervalUs = 12_000_000
const perInterval = 10
const maxGapUs = (3 * minuteUs) / perMinute
const total = minutes * perMinute
const target = 1_425

const isRef = (value) => typeof value === "string" && value.trim() !== ""
const isTime = (value) => Number.isSafeInteger(value) && value >= 0

function requireData(condition, message) {
  if (!condition) throw new Error(message)
}

export function evaluate(trace) {
  requireData(
    trace?.source === "device" || trace?.source === "synthetic",
    "missing trace source"
  )
  requireData(isRef(trace.activityRef), "missing Activity reference")
  requireData(
    isTime(trace.captureUntilUs) &&
      trace.captureUntilUs >= minutes * minuteUs + limitsUs.loket,
    "capture ended before the dispatch window and the final response deadline"
  )
  requireData(
    Array.isArray(trace.attempts) && trace.attempts.length === 2 * total,
    "expected 3000 attempts"
  )
  requireData(
    Array.isArray(trace.coreCommits),
    "missing Core reconciliation export"
  )
  requireData(
    Array.isArray(trace.tickets) &&
      trace.tickets.length === total &&
      trace.tickets.every(isRef) &&
      new Set(trace.tickets).size === total,
    "expected 1500 distinct tickets in the participant roster"
  )
  requireData(
    Array.isArray(trace.venueGrantOwners) &&
      trace.venueGrantOwners.length === total,
    "expected venue grant ownership from Core for all 1500 tickets"
  )
  const expectedTickets = new Set(trace.tickets)
  const grantOwners = new Map()
  for (const [index, row] of trace.venueGrantOwners.entries()) {
    requireData(
      row?.activityRef === trace.activityRef &&
        row.scope === "venue" &&
        isRef(row.venueGrantRef) &&
        !grantOwners.has(row.venueGrantRef) &&
        expectedTickets.delete(row.ticketRef),
      `venue grant ${index + 1}: missing, foreign or duplicate grant or ticket`
    )
    grantOwners.set(row.venueGrantRef, row.ticketRef)
  }
  requireData(
    isRef(trace.dispatchRef) &&
      isRef(trace.coreRef) &&
      Array.isArray(trace.dispatches) &&
      trace.dispatches.length === 2 * total,
    "missing independent dispatch or Core evidence"
  )
  requireData(Array.isArray(trace.captures), "missing device captures")
  const captures = new Set()
  for (const capture of trace.captures) {
    requireData(
      isRef(capture?.deviceRef) &&
        isRef(capture.evidenceRef) &&
        capture.startUs === 0 &&
        isTime(capture.endUs) &&
        capture.endUs >= trace.captureUntilUs &&
        !captures.has(capture.deviceRef),
      "expected one continuous capture for the full run on each device"
    )
    captures.add(capture.deviceRef)
  }

  const flows = Object.fromEntries(
    Object.keys(limitsUs).map((flow) => [
      flow,
      {
        minuteCounts: Array(minutes).fill(0),
        buckets: Array.from(
          { length: (minutes * minuteUs) / intervalUs },
          () => ({
            count: 0,
            first: Infinity,
            last: -Infinity,
          })
        ),
        byParticipant: new Map(),
        summary: { total: 0, onTime: 0, late: 0, timeout: 0, notDisplayed: 0 },
      },
    ])
  )
  const attempts = new Map()
  for (const [index, row] of trace.attempts.entries()) {
    const label = `attempt ${index + 1}`
    requireData(
      row?.activityRef === trace.activityRef,
      `${label}: wrong Activity`
    )
    requireData(
      typeof row.flow === "string" && Object.hasOwn(flows, row.flow),
      `${label}: unknown flow`
    )
    requireData(
      isRef(row.operationRef) && isRef(row.deviceRef),
      `${label}: missing operation or device reference`
    )
    requireData(captures.has(row.deviceRef), `${label}: missing device capture`)
    requireData(
      !attempts.has(row.operationRef),
      `${label}: duplicate operation`
    )
    requireData(
      Number.isInteger(row.participant) &&
        row.participant >= 1 &&
        row.participant <= total,
      `${label}: invalid participant`
    )
    requireData(
      isTime(row.sentUs) && row.sentUs < minutes * minuteUs,
      `${label}: send outside dispatch window`
    )

    const { minuteCounts, buckets, byParticipant, summary } = flows[row.flow]
    requireData(
      !byParticipant.has(row.participant),
      `${label}: repeated participant in flow`
    )
    if (row.outcome === "displayed") {
      requireData(
        isTime(row.displayedUs) &&
          row.displayedUs >= row.sentUs &&
          row.displayedUs <= trace.captureUntilUs,
        `${label}: invalid display time`
      )
      const result =
        row.displayedUs - row.sentUs <= limitsUs[row.flow] ? "onTime" : "late"
      summary[result]++
    } else {
      requireData(
        (row.outcome === "timeout" || row.outcome === "not_displayed") &&
          row.displayedUs === null,
        `${label}: missing or inconsistent outcome`
      )
      const result = row.outcome === "timeout" ? "timeout" : "notDisplayed"
      summary[result]++
    }
    summary.total++
    const bucket = buckets[Math.floor(row.sentUs / intervalUs)]
    minuteCounts[Math.floor(row.sentUs / minuteUs)]++
    bucket.count++
    bucket.first = Math.min(bucket.first, row.sentUs)
    bucket.last = Math.max(bucket.last, row.sentUs)
    byParticipant.set(row.participant, row)
    attempts.set(row.operationRef, row)
  }

  const dispatched = new Set()
  for (const [index, row] of trace.dispatches.entries()) {
    const attempt = attempts.get(row?.operationRef)
    requireData(
      attempt &&
        row.activityRef === trace.activityRef &&
        row.flow === attempt.flow &&
        row.deviceRef === attempt.deviceRef &&
        row.sentUs === attempt.sentUs &&
        !dispatched.has(row.operationRef),
      `dispatch ${index + 1}: missing, duplicate or unmatched device attempt`
    )
    dispatched.add(row.operationRef)
  }

  for (let minute = 0; minute < minutes; minute++) {
    const loket = flows.loket.minuteCounts[minute]
    const gate = flows.gate.minuteCounts[minute]
    requireData(
      loket === perMinute,
      `loket: minute ${minute + 1} has ${loket} sends, expected ${perMinute}`
    )
    requireData(
      gate === perMinute,
      `gate: minute ${minute + 1} has ${gate} sends, expected ${perMinute}`
    )
  }
  for (const [index, loket] of flows.loket.buckets.entries()) {
    const gate = flows.gate.buckets[index]
    requireData(
      loket.count === perInterval && gate.count === perInterval,
      `interval ${index + 1}: expected 10 sends per flow in 12 seconds`
    )
    requireData(
      loket.first < gate.last && gate.first < loket.last,
      `interval ${index + 1}: flows did not overlap`
    )
  }
  for (const [flow, { byParticipant }] of Object.entries(flows)) {
    const sentTimes = Array.from(byParticipant.values(), (row) => row.sentUs)
    sentTimes.sort((a, b) => a - b)
    const boundaries = [0, ...sentTimes, minutes * minuteUs]
    for (let index = 1; index < boundaries.length; index++) {
      requireData(
        boundaries[index] - boundaries[index - 1] <= maxGapUs,
        `${flow}: dispatch gap after ${index - 1} sends exceeds ${maxGapUs} us`
      )
    }
  }

  const wristbands = { loket: new Set(), gate: new Set() }
  const bindings = { loket: new Set(), gate: new Set() }
  const commitOrders = new Set()
  const venueGrants = new Set()
  const commits = new Map()
  for (const [index, row] of trace.coreCommits.entries()) {
    const label = `Core commit ${index + 1}`
    const attempt = attempts.get(row?.operationRef)
    requireData(
      attempt &&
        row.activityRef === trace.activityRef &&
        row.flow === attempt.flow,
      `${label}: unmatched attempt`
    )
    requireData(
      isRef(row.wristbandRef) &&
        isRef(row.bindingRef) &&
        row.ticketRef === trace.tickets[attempt.participant - 1],
      `${label}: missing binding or wristband, or ticket does not match participant roster`
    )
    requireData(
      !commits.has(row.operationRef) &&
        !wristbands[row.flow].has(row.wristbandRef) &&
        !bindings[row.flow].has(row.bindingRef),
      `${label}: duplicate operation, wristband or binding`
    )
    requireData(
      isTime(row.commitOrder) && !commitOrders.has(row.commitOrder),
      `${label}: missing or duplicate Core commit order`
    )
    if (row.flow === "gate") {
      requireData(
        row.venueGrantConsumed === true &&
          isRef(row.venueGrantRef) &&
          !venueGrants.has(row.venueGrantRef),
        `${label}: missing or duplicate venue grant consumption`
      )
      requireData(
        grantOwners.get(row.venueGrantRef) === row.ticketRef,
        `${label}: consumed venue grant does not belong to the check-in ticket`
      )
      venueGrants.add(row.venueGrantRef)
    }
    commits.set(row.operationRef, row)
    commitOrders.add(row.commitOrder)
    wristbands[row.flow].add(row.wristbandRef)
    bindings[row.flow].add(row.bindingRef)
  }

  let reconciledJourneys = 0
  for (const [participant, exchange] of flows.loket.byParticipant) {
    const gate = flows.gate.byParticipant.get(participant)
    const binding = commits.get(exchange.operationRef)
    const checkIn = commits.get(gate.operationRef)
    if (
      exchange.outcome === "displayed" &&
      gate.sentUs > exchange.displayedUs &&
      binding &&
      checkIn &&
      binding.bindingRef === checkIn.bindingRef &&
      binding.wristbandRef === checkIn.wristbandRef &&
      binding.commitOrder < checkIn.commitOrder
    ) {
      reconciledJourneys++
    }
  }

  const loket = flows.loket.summary
  const gate = flows.gate.summary
  return {
    source: trace.source,
    profile: {
      minutes,
      sendsPerFlowPerMinute: perMinute,
      intervalSeconds: 12,
      sendsPerFlowPerInterval: perInterval,
      maxDispatchGapUs: maxGapUs,
    },
    target,
    loket: { ...loket, limitUs: limitsUs.loket },
    gate: { ...gate, limitUs: limitsUs.gate },
    reconciledJourneys,
    passed:
      loket.onTime >= target &&
      gate.onTime >= target &&
      reconciledJourneys === total,
  }
}

if (
  process.argv[1] &&
  import.meta.url === pathToFileURL(process.argv[1]).href
) {
  try {
    requireData(
      process.argv.length === 3,
      "usage: node tests/load/f06-10-evaluate.mjs <trace.json>"
    )
    let trace
    try {
      trace = JSON.parse(readFileSync(process.argv[2], "utf8"))
    } catch {
      throw new Error("cannot read trace as UTF-8 JSON")
    }
    const result = evaluate(trace)
    console.log(JSON.stringify(result, null, 2))
    process.exitCode = result.passed ? 0 : 1
  } catch (error) {
    console.error(`Invalid evidence: ${error.message}`)
    process.exitCode = 2
  }
}
