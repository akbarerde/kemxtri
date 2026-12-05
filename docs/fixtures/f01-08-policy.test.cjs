const assert = require('node:assert/strict')
const { createHmac } = require('node:crypto')
const { test } = require('node:test')
const fixture = require('./f01-08-reliability.json')

// Oracle for the synthetic operation only. The server must use its own typed use case.
function fingerprint(transport, body) {
  const api = transport === 'api'
  const args = [
    body[api ? 'order_id' : 'orderId'],
    body[api ? 'amount_minor' : 'amountMinor'],
    body.currency,
    body.items,
  ]
  return createHmac('sha256', 'f01-08-fixture-only')
    .update(JSON.stringify([1, fixture.fingerprints.operation, args]))
    .digest('hex')
}

for (const vector of fixture.fingerprints.vectors) {
  test(`fingerprint: ${vector.id}`, () => {
    const expected = vector.equivalent
      ? fingerprint('api', vector.equivalent)
      : fingerprint('rpc', fixture.fingerprints.baseline)
    assert.equal(fingerprint(vector.transport, vector.body) === expected, vector.same)
  })
}

test('bounded backoff with deterministic jitter samples', () => {
  const { baseMs, capMs, vectors } = fixture.backoff
  for (const { attempt, sample, delayMs } of vectors) {
    const ceiling = Math.min(capMs, baseMs * 2 ** (attempt - 1))
    assert.equal(Math.floor(ceiling * (0.5 + sample / 2)), delayMs)
  }
})

test('failure projection contains only the local lookup reference and category', () => {
  const { record, expected, forbidden } = fixture.failureProjection
  const { correlationId, category } = record
  const publicFailure = { correlationId, category }
  assert.deepEqual(publicFailure, expected)
  for (const canary of forbidden) {
    assert.equal(JSON.stringify(publicFailure).includes(canary), false)
  }
})
