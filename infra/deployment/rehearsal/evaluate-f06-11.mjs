import { readFileSync } from "node:fs"
import { pathToFileURL } from "node:url"
import { isDeepStrictEqual } from "node:util"

const flows = ["exchange", "checkIn"]
const faults = ["beforeCore", "afterCommit"]
const maxRecoveryMs = 300_000

function requireEvidence(condition, message) {
  if (!condition) throw new Error(message)
}

function alias(value) {
  return typeof value === "string" && /^[\w.-]{1,128}$/.test(value)
}

function operationFields({ ticket, wristband, grant }, flow) {
  requireEvidence(
    alias(ticket) && alias(wristband),
    "Missing ticket or wristband"
  )
  requireEvidence(
    flow === "checkIn" ? alias(grant) : grant === undefined,
    "Invalid consumed grant evidence"
  )
  return { ticket, wristband, grant }
}

function operations(rows, grantByTicket) {
  requireEvidence(Array.isArray(rows), "Missing Core operation ledger")
  const byId = new Map()
  const bindings = new Map()
  const boundWristbands = new Set()
  for (const { id, flow, result, committedMs, effects, ...fields } of rows) {
    requireEvidence(
      alias(id) && !byId.has(id),
      "Invalid or duplicate operation ID"
    )
    requireEvidence(
      flows.includes(flow) && alias(result),
      "Invalid Core result"
    )
    requireEvidence(
      Number.isSafeInteger(committedMs),
      "Missing Core commit time"
    )
    requireEvidence(
      effects === 1,
      "An operation must have exactly one applied effect"
    )
    const row = { flow, result, committedMs, ...operationFields(fields, flow) }
    byId.set(id, row)
    if (flow === "exchange") {
      requireEvidence(
        !bindings.has(row.ticket) && !boundWristbands.has(row.wristband),
        "Duplicate ticket or wristband binding"
      )
      bindings.set(row.ticket, { id, ...row })
      boundWristbands.add(row.wristband)
    }
  }
  const admittedTickets = new Set()
  const consumedGrants = new Set()
  for (const row of byId.values()) {
    if (row.flow !== "checkIn") continue
    const binding = bindings.get(row.ticket)
    requireEvidence(
      binding?.wristband === row.wristband &&
        binding.committedMs <= row.committedMs,
      "Check-in has no matching wristband binding in the ledger"
    )
    requireEvidence(
      !admittedTickets.has(row.ticket) && !consumedGrants.has(row.grant),
      "Duplicate admission or venue grant consumption"
    )
    requireEvidence(
      grantByTicket.get(row.ticket) === row.grant,
      "Venue grant does not belong to the admitted ticket"
    )
    admittedTickets.add(row.ticket)
    consumedGrants.add(row.grant)
  }
  return { byId, bindings }
}

export function evaluateRecovery(evidence) {
  const {
    kind,
    run,
    evidenceRefs,
    timeline,
    verification,
    postSnapshotHold,
    venueGrants,
    wristbandHandoffs,
    devices,
    probes,
    retries,
  } = evidence
  requireEvidence(
    ["synthetic", "rehearsal"].includes(kind),
    "Invalid evidence kind"
  )
  for (const field of ["build", "environment", "tester"]) {
    requireEvidence(alias(run?.[field]), `Missing masked run ${field}`)
  }
  for (const field of [
    "restore",
    "core",
    "clients",
    "retention",
    "timeline",
    "fallback",
  ]) {
    requireEvidence(
      alias(evidenceRefs?.[field]),
      `Missing masked ${field} evidence ref`
    )
  }

  const {
    snapshotMs,
    writesFencedMs,
    restoreCompletedMs,
    retentionReplayedMs,
    verifiedMs,
    openedMs,
    elapsedErrorMs,
  } = timeline
  requireEvidence(
    [
      snapshotMs,
      writesFencedMs,
      restoreCompletedMs,
      verifiedMs,
      openedMs,
      elapsedErrorMs,
    ].every(Number.isSafeInteger) &&
      snapshotMs < 0 &&
      0 <= writesFencedMs &&
      writesFencedMs <= restoreCompletedMs &&
      restoreCompletedMs <= verifiedMs &&
      verifiedMs < openedMs &&
      elapsedErrorMs >= 0,
    "Invalid snapshot, outage, restore, verification, opening or clock evidence"
  )
  for (const check of [
    "postgres",
    "bundles",
    "outbox",
    "inbox",
    "activeSession",
    "revokedSession",
    "deletedProfile",
    "releasedIdentity",
    "overlappingHold",
  ]) {
    requireEvidence(
      verification?.[check] === true,
      `Missing verification for ${check}`
    )
  }
  const { createdMs, dueMs, checkedMs, assignedAccess, unassignedAccess } =
    postSnapshotHold ?? {}
  requireEvidence(
    [createdMs, dueMs, checkedMs].every(Number.isSafeInteger) &&
      snapshotMs < createdMs &&
      createdMs <= writesFencedMs &&
      createdMs < dueMs &&
      Number.isSafeInteger(retentionReplayedMs) &&
      restoreCompletedMs <= retentionReplayedMs &&
      dueMs <= retentionReplayedMs &&
      retentionReplayedMs < checkedMs &&
      checkedMs <= verifiedMs &&
      assignedAccess === true &&
      unassignedAccess === false,
    "Missing verified post-snapshot hold past its original deadline"
  )

  requireEvidence(Array.isArray(venueGrants), "Missing venue grant assignments")
  const grantByTicket = new Map()
  const assignedGrants = new Set()
  for (const { ticket, grant } of venueGrants) {
    requireEvidence(
      alias(ticket) &&
        alias(grant) &&
        !grantByTicket.has(ticket) &&
        !assignedGrants.has(grant),
      "Invalid or duplicate venue grant assignment"
    )
    grantByTicket.set(ticket, grant)
    assignedGrants.add(grant)
  }
  const { byId: confirmed, bindings: originalBindings } = operations(
    evidence.confirmedAtFence,
    grantByTicket
  )
  const { byId: restored } = operations(
    evidence.restoredBeforeOpening,
    grantByTicket
  )
  const { byId: final, bindings: finalBindings } = operations(
    evidence.afterRetries,
    grantByTicket
  )
  requireEvidence(
    Array.isArray(wristbandHandoffs),
    "Missing wristband handoff evidence"
  )
  const handoffs = new Map()
  for (const { id, displayedMs, handedMs } of wristbandHandoffs) {
    const exchange = final.get(id)
    requireEvidence(
      exchange?.flow === "exchange" &&
        !handoffs.has(id) &&
        [displayedMs, handedMs].every(Number.isSafeInteger) &&
        exchange.committedMs <= displayedMs &&
        displayedMs < handedMs,
      "Invalid or duplicate wristband handoff evidence"
    )
    handoffs.set(id, { displayedMs, handedMs })
  }
  requireEvidence(
    [...confirmed.values()].every(
      ({ committedMs }) => committedMs <= writesFencedMs
    ),
    "Core confirmation inventory extends past the write fence"
  )
  for (const flow of flows) {
    requireEvidence(
      [...confirmed.values()].some(
        (row) =>
          row.flow === flow &&
          snapshotMs < row.committedMs &&
          row.committedMs < 0
      ),
      `Missing post-snapshot, pre-outage confirmation for ${flow}`
    )
  }
  const unrecoveredConfirmed = [...confirmed].filter(
    ([id, row]) =>
      !isDeepStrictEqual(row, restored.get(id)) ||
      !isDeepStrictEqual(row, final.get(id))
  ).length
  const unexpectedRestored = [...restored.keys()].filter(
    (id) => !confirmed.has(id)
  ).length

  requireEvidence(
    Array.isArray(retries),
    "Missing interrupted operation evidence"
  )
  const coveredFaults = new Set()
  const retried = new Set()
  const requests = new Set()
  const expectedFinalIds = new Set(confirmed.keys())
  for (const retry of retries) {
    const {
      id,
      flow,
      fault,
      originalRequest,
      originalSentMs,
      faultRef,
      faultMs,
      pendingMs,
      held,
      attempts,
      physicalActionsMs,
      observedUntilMs,
      ...fields
    } = retry
    requireEvidence(
      !retried.has(id) && flows.includes(flow) && faults.includes(fault),
      "Invalid or duplicate interrupted operation"
    )
    retried.add(id)
    requireEvidence(
      alias(originalRequest) &&
        !requests.has(originalRequest) &&
        alias(faultRef) &&
        [originalSentMs, faultMs, pendingMs].every(Number.isSafeInteger) &&
        snapshotMs < originalSentMs &&
        originalSentMs <= faultMs &&
        faultMs <= writesFencedMs,
      "Missing correlated original request or interruption evidence"
    )
    requireEvidence(
      faultMs <= pendingMs && pendingMs < openedMs && held === true,
      "Missing pending display or physical hold"
    )
    requests.add(originalRequest)
    const row = final.get(id)
    const expectedFields = operationFields(fields, flow)
    requireEvidence(
      row?.flow === flow &&
        isDeepStrictEqual(expectedFields, operationFields(row, flow)),
      "Retry did not preserve the expected binding or grant"
    )
    const original = confirmed.get(id)
    if (flow === "checkIn") {
      const binding = originalBindings.get(row.ticket)
      requireEvidence(
        binding?.wristband === row.wristband &&
          binding.committedMs < originalSentMs,
        "Gate interruption started before the wristband was bound"
      )
      requireEvidence(
        handoffs.get(binding.id)?.handedMs < originalSentMs,
        "Gate interruption started before wristband handoff"
      )
    }
    if (fault === "afterCommit") {
      requireEvidence(
        original &&
          originalSentMs <= original.committedMs &&
          original.committedMs < faultMs &&
          isDeepStrictEqual(original, row),
        "Missing commit before response loss or original result on retry"
      )
    } else {
      requireEvidence(
        !original && !restored.has(id) && row.committedMs >= openedMs,
        "Operation interrupted before Core was already applied"
      )
    }
    requireEvidence(
      Array.isArray(attempts) && attempts.length >= 2,
      "Missing separate retry attempts"
    )
    let previousDisplayMs = openedMs - 1
    for (const {
      request,
      id: attemptedId,
      result,
      sentMs,
      displayedMs,
    } of attempts) {
      requireEvidence(
        alias(request) && !requests.has(request),
        "Missing or duplicate retry request evidence"
      )
      requests.add(request)
      requireEvidence(
        attemptedId === id &&
          result === row.result &&
          [sentMs, displayedMs].every(Number.isSafeInteger) &&
          sentMs > previousDisplayMs &&
          displayedMs >= Math.max(sentMs, row.committedMs),
        "Retries did not return one stable result under the original ID"
      )
      previousDisplayMs = displayedMs
    }
    requireEvidence(
      fault === "afterCommit" || attempts[0].sentMs <= row.committedMs,
      "A retry committed before its first dispatch"
    )
    requireEvidence(
      Array.isArray(physicalActionsMs) &&
        physicalActionsMs.length === 1 &&
        Number.isSafeInteger(physicalActionsMs[0]) &&
        attempts[0].displayedMs < physicalActionsMs[0] &&
        physicalActionsMs[0] < attempts[1].sentMs &&
        Number.isSafeInteger(observedUntilMs) &&
        observedUntilMs > previousDisplayMs,
      "Missing exactly one physical action observed through the final retry"
    )
    if (flow === "exchange") {
      requireEvidence(
        !handoffs.has(id),
        "Duplicate wristband handoff evidence for a retried exchange"
      )
      handoffs.set(id, {
        displayedMs: attempts[0].displayedMs,
        handedMs: physicalActionsMs[0],
      })
    }
    expectedFinalIds.add(id)
    coveredFaults.add(`${flow}.${fault}`)
  }
  requireEvidence(
    coveredFaults.size === flows.length * faults.length,
    "Missing a flow/fault combination"
  )

  requireEvidence(
    Array.isArray(devices) && Array.isArray(probes),
    "Missing Team device evidence"
  )
  const roster = new Map()
  for (const { id, flow } of devices) {
    requireEvidence(
      alias(id) && flows.includes(flow) && !roster.has(id),
      "Invalid or duplicate Team device"
    )
    roster.set(id, flow)
  }
  const seenDevices = new Set()
  const displayedTimes = new Map(flows.map((flow) => [flow, null]))
  for (const { device, request, id, result, sentMs, displayedMs } of probes) {
    const flow = roster.get(device)
    const row = final.get(id)
    requireEvidence(
      flow &&
        alias(request) &&
        !requests.has(request) &&
        !seenDevices.has(device) &&
        !expectedFinalIds.has(id) &&
        row?.flow === flow &&
        row.result === result &&
        [sentMs, displayedMs].every(Number.isSafeInteger) &&
        openedMs <= sentMs &&
        sentMs <= row.committedMs &&
        (flow === "exchange" ||
          finalBindings.get(row.ticket).committedMs < sentMs) &&
        displayedMs >= row.committedMs,
      "Missing, duplicate or invalid fresh Team result after opening"
    )
    if (flow === "checkIn") {
      const binding = finalBindings.get(row.ticket)
      requireEvidence(
        handoffs.get(binding.id)?.handedMs < sentMs,
        "Gate probe started before wristband handoff"
      )
    } else if (handoffs.has(id)) {
      requireEvidence(
        handoffs.get(id).displayedMs === displayedMs,
        "Exchange probe and handoff trace show different confirmation times"
      )
    }
    requests.add(request)
    seenDevices.add(device)
    expectedFinalIds.add(id)
    displayedTimes.set(
      flow,
      Math.max(displayedTimes.get(flow) ?? 0, displayedMs)
    )
  }
  requireEvidence(
    seenDevices.size === roster.size &&
      flows.every((flow) => displayedTimes.get(flow) !== null),
    "A Team device or flow has no valid result"
  )
  for (const row of final.values()) {
    if (row.flow !== "checkIn") continue
    const binding = finalBindings.get(row.ticket)
    requireEvidence(
      handoffs.get(binding.id)?.handedMs < row.committedMs,
      "Check-in committed before wristband handoff"
    )
  }

  const rtoUpperBoundMs = Math.max(...displayedTimes.values()) + elapsedErrorMs
  const failures = []
  if (rtoUpperBoundMs > maxRecoveryMs)
    failures.push("Slowest Team device exceeded 300000 ms")
  if (unrecoveredConfirmed)
    failures.push("A confirmed operation was lost or changed")
  if (unexpectedRestored)
    failures.push("Restore introduced an unexpected operation")
  if ([...final.keys()].some((id) => !expectedFinalIds.has(id))) {
    failures.push(
      "Retry or device validation introduced an unexpected operation"
    )
  }
  return {
    kind,
    evidencePass: failures.length === 0,
    restoreCompletedMs,
    latestDisplayMs: Object.fromEntries(displayedTimes),
    rtoUpperBoundMs,
    unrecoveredConfirmed,
    failures,
  }
}

if (
  process.argv[1] &&
  pathToFileURL(process.argv[1]).href === import.meta.url
) {
  let evidence
  try {
    if (process.argv.length !== 3) throw new Error()
    evidence = JSON.parse(readFileSync(process.argv[2], "utf8"))
  } catch {
    console.error(
      "Usage: node infra/deployment/rehearsal/evaluate-f06-11.mjs <readable evidence.json>"
    )
    process.exitCode = 1
  }
  if (process.exitCode !== 1) {
    try {
      const result = evaluateRecovery(evidence)
      console.log(JSON.stringify(result, null, 2))
      if (!result.evidencePass) process.exitCode = 1
    } catch (error) {
      console.error(
        error instanceof TypeError
          ? "Malformed recovery evidence"
          : error.message
      )
      process.exitCode = 1
    }
  }
}
