import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import test from "node:test"
import { evaluateRecovery } from "./evaluate-f06-11.mjs"

function fixture() {
  return JSON.parse(
    readFileSync(
      new URL("./fixtures/f06-11-synthetic.json", import.meta.url),
      "utf8"
    )
  )
}

test("accepts the slowest device at exactly five minutes with zero loss", () => {
  assert.deepEqual(evaluateRecovery(fixture()), {
    kind: "synthetic",
    evidencePass: true,
    restoreCompletedMs: 65000,
    latestDisplayMs: { exchange: 105000, checkIn: 299995 },
    rtoUpperBoundMs: 300000,
    unrecoveredConfirmed: 0,
    failures: [],
  })
})

test("restore finishes early but a second gate misses the deadline by one millisecond", () => {
  const evidence = fixture()
  evidence.probes[2].displayedMs++
  const result = evaluateRecovery(evidence)
  assert.equal(result.evidencePass, false)
  assert.equal(result.restoreCompletedMs, 65000)
  assert.equal(result.rtoUpperBoundMs, 300001)
})

test("restore completion without confirmed UI results cannot pass", () => {
  for (const device of ["loket-a", "gate-a", "gate-b"]) {
    const evidence = fixture()
    evidence.probes = evidence.probes.filter((probe) => probe.device !== device)
    assert.throws(() => evaluateRecovery(evidence), /no valid result/)
  }
})

test("a fresh probe must be dispatched after opening and before its commit", () => {
  for (const sentMs of [-1, 104001]) {
    const evidence = fixture()
    evidence.probes[0].sentMs = sentMs
    assert.throws(() => evaluateRecovery(evidence), /invalid fresh Team result/)
  }
  const evidence = fixture()
  evidence.probes[1].sentMs = 103000
  assert.throws(() => evaluateRecovery(evidence), /invalid fresh Team result/)
})

test("a gate probe cannot count before the wristband is physically handed over", () => {
  const evidence = fixture()
  evidence.venueGrants.find((row) => row.ticket === "t-d").ticket = "t-b"
  const gate = evidence.afterRetries.find(
    (row) => row.id === "check-in-probe-b"
  )
  Object.assign(gate, { ticket: "t-b", wristband: "w-b", committedMs: 95800 })
  const probe = evidence.probes.find((row) => row.id === gate.id)
  Object.assign(probe, { sentMs: 94800, displayedMs: 96000 })
  assert.throws(
    () => evaluateRecovery(evidence),
    /probe started before wristband handoff/
  )
  probe.sentMs = 95500
  assert.equal(evaluateRecovery(evidence).evidencePass, true)
})

test("loss or change of either kind of post-snapshot confirmation fails RPO", () => {
  const evidence = fixture()
  evidence.restoredBeforeOpening = evidence.restoredBeforeOpening.filter(
    (row) => row.id !== "exchange-gate-probe"
  )
  evidence.restoredBeforeOpening.find(
    (row) => row.id === "check-in-lost-response"
  ).result = "c-wrong"
  const result = evaluateRecovery(evidence)
  assert.equal(result.evidencePass, false)
  assert.equal(result.unrecoveredConfirmed, 2)
})

test("a late in-flight commit cannot replace pre-outage UAT-100 coverage", () => {
  const evidence = fixture()
  for (const field of [
    "confirmedAtFence",
    "restoredBeforeOpening",
    "afterRetries",
  ]) {
    evidence[field].find(
      (row) => row.id === "check-in-pre-outage"
    ).committedMs = 100
  }
  assert.throws(
    () => evaluateRecovery(evidence),
    /pre-outage confirmation for checkIn/
  )
})

test("different operation IDs cannot bind the same ticket or wristband", () => {
  for (const field of ["ticket", "wristband"]) {
    const evidence = fixture()
    const row = evidence.afterRetries.find(
      (item) => item.id === "exchange-not-delivered"
    )
    const duplicate = {
      ...row,
      id: "replacement-id",
      ticket: "t-new",
      wristband: "w-new",
    }
    duplicate[field] = row[field]
    evidence.afterRetries.push(duplicate)
    assert.throws(
      () => evaluateRecovery(evidence),
      /duplicate ticket or wristband binding/i
    )
  }
})

test("gate probes cannot repeat a venue admission or consume another ticket's grant", () => {
  const evidence = fixture()
  const first = evidence.afterRetries.find(
    (row) => row.id === "check-in-probe-a"
  )
  const second = evidence.afterRetries.find(
    (row) => row.id === "check-in-probe-b"
  )
  const grant = second.grant
  second.grant = first.grant
  assert.throws(
    () => evaluateRecovery(evidence),
    /duplicate admission or venue grant/i
  )
  Object.assign(second, {
    grant,
    ticket: first.ticket,
    wristband: first.wristband,
  })
  assert.throws(
    () => evaluateRecovery(evidence),
    /duplicate admission or venue grant/i
  )
})

test("both gate probes fail reconciliation if their grants are swapped", () => {
  const evidence = fixture()
  const first = evidence.afterRetries.find(
    (row) => row.id === "check-in-probe-a"
  )
  const second = evidence.afterRetries.find(
    (row) => row.id === "check-in-probe-b"
  )
  const firstGrant = first.grant
  first.grant = second.grant
  second.grant = firstGrant
  assert.throws(
    () => evaluateRecovery(evidence),
    /grant does not belong to the admitted ticket/
  )
})

test("a replacement may not count as the original operation or duplicate its effect", () => {
  const evidence = fixture()
  const row = evidence.afterRetries.find(
    (item) => item.id === "exchange-not-delivered"
  )
  row.effects = 2
  assert.throws(() => evaluateRecovery(evidence), /exactly one applied effect/)
  row.effects = 1
  evidence.afterRetries.push({
    ...row,
    id: "replacement-id",
    ticket: "t-new",
    wristband: "w-new",
  })
  assert.equal(evaluateRecovery(evidence).evidencePass, false)
  evidence.retries[0].attempts[1].id = "replacement-id"
  assert.throws(() => evaluateRecovery(evidence), /original ID/)
  evidence.retries[0].attempts[1] = evidence.retries[0].attempts[0]
  assert.throws(() => evaluateRecovery(evidence), /duplicate retry request/)
})

test("both flows need both fault timings, pending state and a physical hold", () => {
  const evidence = fixture()
  evidence.retries[0].held = false
  assert.throws(() => evaluateRecovery(evidence), /physical hold/)
  evidence.retries.shift()
  assert.throws(() => evaluateRecovery(evidence), /flow\/fault combination/)
})

test("request and retry timestamps must establish interruption and replay order", () => {
  const evidence = fixture()
  const afterCommit = evidence.retries[0]
  afterCommit.faultMs = -1100
  assert.throws(() => evaluateRecovery(evidence), /commit before response loss/)
  afterCommit.faultMs = -900
  afterCommit.attempts.reverse()
  assert.throws(
    () => evaluateRecovery(evidence),
    /stable result under the original ID/
  )
  afterCommit.attempts.reverse()
  const beforeCore = evidence.retries[2]
  beforeCore.attempts[0].sentMs = 94900
  assert.throws(
    () => evaluateRecovery(evidence),
    /committed before its first dispatch/
  )
})

test("both gate fault cases require a wristband bound before the original dispatch", () => {
  const beforeCore = fixture()
  beforeCore.venueGrants.find((row) => row.ticket === "t-e").ticket = "t-b"
  for (const ledger of [beforeCore.retries, beforeCore.afterRetries]) {
    Object.assign(
      ledger.find((row) => row.id === "check-in-not-delivered"),
      { ticket: "t-b", wristband: "w-b" }
    )
  }
  assert.throws(
    () => evaluateRecovery(beforeCore),
    /interruption started before the wristband was bound/
  )

  const afterCommit = fixture()
  for (const field of [
    "confirmedAtFence",
    "restoredBeforeOpening",
    "afterRetries",
  ]) {
    afterCommit[field].find(
      (row) => row.id === "exchange-gate-after-commit"
    ).committedMs = -5
  }
  Object.assign(
    afterCommit.wristbandHandoffs.find(
      (row) => row.id === "exchange-gate-after-commit"
    ),
    { displayedMs: -4, handedMs: -3 }
  )
  assert.throws(
    () => evaluateRecovery(afterCommit),
    /interruption started before the wristband was bound/
  )
})

test("a gate fault cannot start before the bound wristband is handed over", () => {
  const evidence = fixture()
  evidence.wristbandHandoffs.find(
    (row) => row.id === "exchange-gate-retry"
  ).handedMs = -20
  assert.throws(
    () => evaluateRecovery(evidence),
    /interruption started before wristband handoff/
  )
})

test("the physical action happens once after confirmation and stays single through replays", () => {
  const evidence = fixture()
  const retry = evidence.retries[0]
  retry.physicalActionsMs.push(retry.attempts[1].displayedMs + 1)
  assert.throws(() => evaluateRecovery(evidence), /exactly one physical action/)
  retry.physicalActionsMs = [retry.attempts[0].displayedMs - 1]
  assert.throws(() => evaluateRecovery(evidence), /exactly one physical action/)
  retry.physicalActionsMs = [retry.attempts[0].displayedMs]
  assert.throws(() => evaluateRecovery(evidence), /exactly one physical action/)
  retry.physicalActionsMs = [retry.attempts[0].displayedMs + 1]
  retry.observedUntilMs = retry.attempts[1].displayedMs
  assert.throws(() => evaluateRecovery(evidence), /exactly one physical action/)
})

test("retention, session and worker evidence is required before opening", () => {
  const evidence = fixture()
  for (const key of [
    "deletedProfile",
    "releasedIdentity",
    "overlappingHold",
    "inbox",
    "revokedSession",
  ]) {
    evidence.verification[key] = false
    assert.throws(() => evaluateRecovery(evidence), new RegExp(key))
    evidence.verification[key] = true
  }
  evidence.timeline.verifiedMs = evidence.timeline.openedMs
  assert.throws(() => evaluateRecovery(evidence), /verification/)
})

test("a new hold must protect overdue data only for assigned staff", () => {
  for (const [field, value] of [
    ["createdMs", -120000],
    ["dueMs", 88001],
    ["checkedMs", 50000],
    ["checkedMs", 85000],
    ["unassignedAccess", true],
  ]) {
    const evidence = fixture()
    evidence.postSnapshotHold[field] = value
    assert.throws(() => evaluateRecovery(evidence), /post-snapshot hold/)
  }
  const evidence = fixture()
  delete evidence.evidenceRefs.fallback
  assert.throws(() => evaluateRecovery(evidence), /fallback evidence ref/)
})
