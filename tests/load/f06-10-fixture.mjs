import { writeFileSync } from "node:fs"
import { pathToFileURL } from "node:url"

export function syntheticTrace() {
  const activityRef = "synthetic-activity"
  const captureUntilUs = 1_802_000_000
  const tickets = []
  const venueGrantOwners = []
  const attempts = []
  const dispatches = []
  const coreCommits = []
  for (let participant = 1; participant <= 1_500; participant++) {
    const minute = Math.floor((participant - 1) / 50)
    const slot = (participant - 1) % 50
    const exchangeUs =
      minute * 60_000_000 +
      Math.floor(slot / 10) * 12_000_000 +
      (slot % 10) * 1_000_000
    const ticketRef = `ticket-${participant}`
    const wristbandRef = `band-${participant}`
    const bindingRef = `binding-${participant}`
    const venueGrantRef = `grant-${participant}`
    tickets.push(ticketRef)
    venueGrantOwners.push({
      activityRef,
      ticketRef,
      venueGrantRef,
      scope: "venue",
    })
    for (const flow of ["loket", "gate"]) {
      const operationRef = `${flow}-${participant}`
      const sentUs = flow === "loket" ? exchangeUs : exchangeUs + 2_500_000
      let outcome = "displayed"
      let displayedUs = sentUs + (flow === "loket" ? 2_000_000 : 1_000_000)
      if (participant <= 75 && flow === "loket") displayedUs++
      if (participant <= 75 && flow === "gate") {
        outcome = participant <= 40 ? "timeout" : "not_displayed"
        displayedUs = null
      }
      const dispatch = {
        activityRef,
        flow,
        operationRef,
        deviceRef: `${flow}-${slot % 4}`,
        sentUs,
      }
      dispatches.push(dispatch)
      attempts.push({ ...dispatch, participant, outcome, displayedUs })
      const venueGrant =
        flow === "gate"
          ? {
              venueGrantRef,
              venueGrantConsumed: true,
            }
          : {}
      coreCommits.push({
        activityRef,
        flow,
        operationRef,
        ticketRef,
        wristbandRef,
        bindingRef,
        commitOrder: sentUs,
        ...venueGrant,
      })
    }
  }
  const captures = Array.from(
    new Set(dispatches.map((row) => row.deviceRef)),
    (deviceRef) => ({
      deviceRef,
      evidenceRef: `synthetic-capture-${deviceRef}`,
      startUs: 0,
      endUs: captureUntilUs,
    })
  )
  return {
    source: "synthetic",
    activityRef,
    captureUntilUs,
    tickets,
    venueGrantOwners,
    captures,
    dispatchRef: "synthetic-dispatch",
    coreRef: "synthetic-core",
    dispatches,
    attempts,
    coreCommits,
  }
}

if (
  process.argv[1] &&
  import.meta.url === pathToFileURL(process.argv[1]).href
) {
  if (process.argv.length === 3) {
    writeFileSync(process.argv[2], JSON.stringify(syntheticTrace()), {
      flag: "wx",
    })
  } else {
    console.error("Usage: node tests/load/f06-10-fixture.mjs <new-trace.json>")
    process.exitCode = 2
  }
}
