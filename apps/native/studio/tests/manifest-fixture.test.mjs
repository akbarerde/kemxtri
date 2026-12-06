import assert from "node:assert/strict"
import { createHash } from "node:crypto"
import { readFileSync } from "node:fs"
import test from "node:test"

const readFixture = (name) =>
  readFileSync(new URL(`./f04-02/${name}`, import.meta.url))
const fixture = JSON.parse(readFixture("batches.json").toString("utf8"))
const artwork = readFixture(fixture.artwork)
const [firstBatch, secondBatch] = fixture.batches
const sha256 = (bytes) => createHash("sha256").update(bytes).digest("hex")

function validateFormat(config, maxDigits) {
  assert.ok(
    config !== null && typeof config === "object" && !Array.isArray(config),
    "feature configuration"
  )
  const { prefix, digits } = config
  assert.ok(
    typeof prefix === "string" && prefix.length <= 4 && !/[^A-Z0-9]/.test(prefix),
    "approved prefix"
  )
  assert.ok(
    Number.isInteger(digits) && digits > 0 && digits <= maxDigits,
    "approved width"
  )
}

// The fixture holds already-issued strings. Validate before joining cells so
// user-controlled text can never become a formula, delimiter or record break.
function encodeRows({ manifest, numbering, qr, units }) {
  assert.ok(
    Number.isSafeInteger(manifest.quantity) && manifest.quantity > 0,
    "positive quantity"
  )
  assert.equal(units.length, manifest.quantity, "row count")
  const hasNumber = numbering !== null
  const hasQr = qr !== null
  assert.equal(manifest.features.sequenceNumber, hasNumber, "number feature")
  assert.equal(manifest.features.qr, hasQr, "QR feature")
  if (hasNumber) {
    validateFormat(numbering, 6)
    assert.ok(
      Number.isSafeInteger(numbering.first) && numbering.first >= 0,
      "first number"
    )
    assert.ok(
      numbering.first + units.length - 1 < 10 ** numbering.digits,
      "number range"
    )
  }
  if (hasQr) validateFormat(qr, 10)

  const seenQr = new Set()
  const lines = units.map((cells, index) => {
    assert.ok(Array.isArray(cells) && cells.length === 3, "record shape")
    const [row, sequenceNumber, uid] = cells
    assert.equal(row, index + 1, "row order")
    const approvedNumber = hasNumber
      ? numbering.prefix + String(numbering.first + index).padStart(numbering.digits, "0")
      : ""
    assert.equal(sequenceNumber, approvedNumber, "approved sequence number")
    if (hasQr) {
      assert.equal(typeof uid, "string", "QR type")
      const numeric = uid.slice(qr.prefix.length)
      assert.ok(
        uid.startsWith(qr.prefix) &&
          numeric.length === qr.digits &&
          !/[^0-9]/.test(numeric),
        "approved QR format"
      )
      assert.ok(!seenQr.has(uid), "duplicate QR")
      seenQr.add(uid)
    } else {
      assert.equal(uid, "", "disabled QR")
    }
    return `${row},${sequenceNumber},${uid}`
  })
  return Buffer.from(`row,sequence_number,qr_uid\n${lines.join("\n")}\n`, "utf8")
}

function exportFixture(batch) {
  const csv = encodeRows(batch)
  return { manifest: { ...batch.manifest, csvSha256: sha256(csv) }, csv }
}

function verifyPackage(batch, candidate, artworkBytes = artwork) {
  assert.equal(candidate.manifest.exportVersion, 1, "export version")
  assert.deepEqual(candidate.manifest, batch.manifest, "approved batch metadata")
  assert.equal(
    sha256(artworkBytes),
    candidate.manifest.artworkSha256,
    "artwork checksum"
  )
  assert.equal(
    sha256(candidate.csv),
    candidate.manifest.csvSha256,
    "CSV checksum"
  )
  assert.deepEqual(candidate.csv, encodeRows(batch), "approved rows")
}

for (const batch of fixture.batches) {
  test(`re-export ${batch.manifest.batchId} matches the manifest and exact UTF-8 bytes`, () => {
    const before = structuredClone(batch)
    const first = exportFixture(batch)
    const retry = exportFixture(batch)

    verifyPackage(batch, first)
    verifyPackage(batch, retry)
    assert.deepEqual(first, retry)
    assert.deepEqual(first.csv, readFixture(batch.csv))
    assert.deepEqual(batch, before)
  })
}

test("one item's second batch continues the numbers and keeps the stored UID order", () => {
  assert.equal(firstBatch.manifest.orderItemId, secondBatch.manifest.orderItemId)
  assert.equal(firstBatch.units.at(-1)[1], "VIP000003")
  assert.deepEqual(secondBatch.units[0], [1, "VIP000004", "Q0000000012"])
  const uids = fixture.batches
    .flatMap(({ units }) => units.map((row) => row[2]))
    .filter(Boolean)
  assert.equal(new Set(uids).size, uids.length)
})

test("rejects missing, extra, repeated and reordered records", () => {
  for (const units of [
    firstBatch.units.slice(1),
    [...firstBatch.units, firstBatch.units[0]],
    [firstBatch.units[0], firstBatch.units[0], firstBatch.units[2]],
    firstBatch.units.toReversed(),
  ]) {
    assert.throws(
      () => exportFixture({ ...firstBatch, units }),
      /row count|row order/
    )
  }
  const batch = structuredClone(firstBatch)
  batch.units[1][1] = batch.units[0][1]
  assert.throws(() => exportFixture(batch), /approved sequence number/)
  batch.units[1][1] = firstBatch.units[1][1]
  batch.units[1][2] = batch.units[0][2]
  assert.throws(() => exportFixture(batch), /duplicate QR/)
})

test("rejects unsafe cells, wrong widths and coercing stored codes to numbers", () => {
  for (const value of [
    "=1+1",
    "+1",
    "-1",
    "@SUM(A1)",
    "\t=1+1",
    "\r=1+1",
    'Q","x',
    "Q0000000007\n",
    7,
  ]) {
    const batch = structuredClone(firstBatch)
    batch.units[0][2] = value
    assert.throws(() => exportFixture(batch), /approved QR format|QR type/)
    batch.units[0][1] = value
    assert.throws(() => exportFixture(batch), /approved sequence number/)
  }
  const batch = structuredClone(firstBatch)
  batch.numbering.first = 999999
  assert.throws(() => exportFixture(batch), /number range/)
  batch.numbering.first = 1
  batch.qr.digits = 11
  assert.throws(() => exportFixture(batch), /approved width/)
  batch.qr.digits = 10
  batch.qr.prefix = "BAD\n"
  assert.throws(() => exportFixture(batch), /approved prefix/)
})

test("rejects non-string prefixes even when they coerce to valid text", () => {
  for (const feature of ["numbering", "qr"]) {
    const batch = structuredClone(firstBatch)
    batch[feature].prefix = [batch[feature].prefix]
    assert.throws(() => exportFixture(batch), /approved prefix/)
  }
})

test("requires an array of exactly three cells per record", () => {
  const cells = firstBatch.units[0]
  for (const malformed of [
    [...cells, "=1+1"],
    cells.slice(0, 2),
    { ...cells, length: 3 },
  ]) {
    const batch = structuredClone(firstBatch)
    batch.units[0] = malformed
    assert.throws(() => exportFixture(batch), /record shape/)
  }
})

test("rejects values for unpurchased features and missing values for enabled features", () => {
  const plain = structuredClone(fixture.batches.at(-1))
  plain.units[0][1] = "000001"
  assert.throws(() => exportFixture(plain), /approved sequence number/)
  plain.units[0][1] = ""
  plain.units[0][2] = "0000000001"
  assert.throws(() => exportFixture(plain), /disabled QR/)
  const batch = structuredClone(firstBatch)
  batch.units[0][2] = ""
  assert.throws(() => exportFixture(batch), /approved QR format/)
})

test("requires object configuration for each enabled feature", () => {
  for (const [feature, cellIndex] of [["numbering", 1], ["qr", 2]]) {
    for (const invalid of [false, 0, "", undefined, [], {}]) {
      const batch = structuredClone(firstBatch)
      if (invalid === undefined) {
        delete batch[feature]
      } else {
        batch[feature] = invalid
      }
      for (const row of batch.units) row[cellIndex] = ""
      assert.throws(
        () => exportFixture(batch),
        /feature configuration|approved prefix/
      )
    }
  }
})

test("rejects unknown export versions and mismatched batch, approval or features", () => {
  const candidate = exportFixture(firstBatch)
  const changes = {
    batchId: secondBatch.manifest.batchId,
    orderItemId: "fixture-other-item",
    designRevision: "fixture-design-a-r2",
    templateVersion: "fixture-template-v2",
    artworkSha256: "0".repeat(64),
    features: { sequenceNumber: true, qr: false },
    quantity: 4,
    csvSha256: "0".repeat(64),
  }
  for (const [field, value] of Object.entries(changes)) {
    const manifest = { ...candidate.manifest, [field]: value }
    assert.throws(
      () => verifyPackage(firstBatch, { ...candidate, manifest }),
      /batch metadata/
    )
  }
  const manifest = { ...candidate.manifest, exportVersion: 2 }
  assert.throws(
    () => verifyPackage(firstBatch, { ...candidate, manifest }),
    /export version/
  )
})

test("rejects tampered artwork and CSV even when the download supplies a new checksum", () => {
  const candidate = exportFixture(firstBatch)
  assert.throws(
    () => verifyPackage(firstBatch, candidate, Buffer.from("different")),
    /artwork checksum/
  )

  const csv = Buffer.from(
    candidate.csv.toString("utf8").replace("Q0000000007", "Q0000000099"),
    "utf8"
  )
  assert.throws(() => verifyPackage(firstBatch, { ...candidate, csv }), /CSV checksum/)
  const manifest = { ...candidate.manifest, csvSha256: sha256(csv) }
  assert.throws(() => verifyPackage(firstBatch, { manifest, csv }), /batch metadata/)
})
