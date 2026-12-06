import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

// Check the offline fixture's expectations so the checkout UAT can reuse them.
const { environment, currency, checkout, payments } = JSON.parse(
  readFileSync(new URL("./f05-02-ticket-payments.json", import.meta.url), "utf8"),
);

function eligibleOptions({ quantityByType, configured }) {
  const count = Object.values(quantityByType).reduce((sum, qty) => sum + qty, 0);
  return configured.filter((code) => {
    const evidence = checkout.channels[code];
    return (
      evidence?.singleFull === "pass" &&
      evidence.singlePartial === "pass" &&
      (count === 1 || evidence.groupSizes.includes(count))
    );
  });
}

for (const [name, snapshot] of Object.entries(checkout.snapshots)) {
  test(`display options for ${name}`, () => {
    assert.deepEqual(eligibleOptions(snapshot), snapshot.expectedOptions);
  });
}

for (const attempt of checkout.attempts) {
  test(attempt.name, () => {
    const shownOptions = eligibleOptions(checkout.snapshots[attempt.shown]);
    assert.ok(shownOptions.includes(attempt.selected));

    const currentOptions = eligibleOptions(checkout.snapshots[attempt.beforeInstructions]);
    const instructionsIssued = currentOptions.includes(attempt.selected);
    const preparationReleased = currentOptions.length === 0;
    let buyerNotice = null;
    if (preparationReleased) buyerNotice = "no_eligible_channel";
    else if (!instructionsIssued) buyerNotice = "ineligible_selection";

    assert.deepEqual({ instructionsIssued, buyerNotice, preparationReleased }, attempt.expected);
  });
}

test("each eligible channel has separate full and partial single-ticket refunds", () => {
  const singlePayments = Object.values(payments).filter((payment) => payment.tickets.length === 1);
  const eligible = new Set(Object.values(checkout.snapshots).flatMap(eligibleOptions));
  assert.deepEqual(new Set(singlePayments.map((payment) => payment.channel)), eligible);
  for (const channel of eligible) {
    const cases = singlePayments.filter((payment) => payment.channel === channel);
    assert.equal(cases.length, 2, channel);
    const full = cases.find((payment) => payment.refunds[0].amount === payment.paid);
    const partial = cases.find((payment) => payment.refunds[0].amount < payment.paid);
    assert.ok(full && partial, channel);
    assert.notEqual(full.paymentId, partial.paymentId, channel);
  }
});

test("refund amounts reconcile by synthetic IDR payment and ticket", () => {
  assert.equal(environment, "synthetic");
  assert.equal(currency, "IDR");
  const scenarios = Object.values(payments);
  assert.equal(new Set(scenarios.map((payment) => payment.paymentId)).size, scenarios.length);
  for (const payment of scenarios) {
    assert.ok(typeof payment.paymentId === "string" && payment.paymentId.trim());
    assert.ok(Number.isSafeInteger(payment.paid) && payment.paid > 0);
    for (const { serviceFee } of payment.tickets) {
      assert.ok(Number.isSafeInteger(serviceFee) && serviceFee >= 0);
    }
    const tickets = new Map(payment.tickets.map((ticket) => [ticket.id, ticket]));
    assert.equal(tickets.size, payment.tickets.length);
    assert.equal(payment.refunds.length, tickets.size);
    for (const field of ["ticketId", "reference", "refundId"]) {
      const values = payment.refunds.map((refund) => refund[field]);
      assert.ok(values.every((value) => typeof value === "string" && value.trim()), field);
      assert.equal(new Set(values).size, tickets.size, field);
    }
    assert.equal(
      payment.paid,
      payment.tickets.reduce((sum, ticket) => sum + ticket.priceAfterDiscount + ticket.serviceFee, 0),
    );
    for (const refund of payment.refunds) {
      assert.ok(Number.isSafeInteger(refund.amount) && refund.amount > 0);
      assert.equal(refund.amount, tickets.get(refund.ticketId)?.priceAfterDiscount);
      assert.equal(refund.status, "SUCCEEDED");
      assert.ok(Date.parse(refund.fundedAt) > Date.parse(payment.paidAt));
    }
    const totalRefunded = payment.refunds.reduce((sum, refund) => sum + refund.amount, 0);
    assert.ok(totalRefunded <= payment.paid);
  }
});

test("each supported synthetic group size has per-ticket refunds funded on different days", () => {
  const groups = Object.values(payments).filter((payment) => payment.tickets.length > 1);
  for (const [channel, evidence] of Object.entries(checkout.channels)) {
    const cases = groups.filter((payment) => payment.channel === channel);
    const sizes = new Set(cases.map((payment) => payment.tickets.length));
    assert.deepEqual(sizes, new Set(evidence.groupSizes), channel);
  }
  for (const payment of groups) {
    assert.ok(Object.hasOwn(checkout.channels, payment.channel), payment.channel);
    const fundedDays = payment.refunds.map((refund) => refund.fundedAt.slice(0, 10));
    assert.equal(new Set(fundedDays).size, payment.tickets.length);
  }
});

test("the group checkpoint preserves the third ticket and the second refund on replay", () => {
  const { paymentId, tickets, refunds, uat133Checkpoint } = payments.group;
  const [first, second, third] = refunds;
  const { beforeRetry, retry, afterRetry } = uat133Checkpoint;
  assert.equal(tickets.length, 3);
  const fundedDays = refunds.map((refund) => refund.fundedAt.slice(0, 10));
  assert.ok(fundedDays[0] < fundedDays[1] && fundedDays[1] < fundedDays[2]);
  const remainingValidTickets = tickets.filter(
    (ticket) => ticket.id !== first.ticketId && ticket.id !== second.ticketId,
  );
  assert.deepEqual(remainingValidTickets.map((ticket) => ticket.id), [third.ticketId]);
  assert.equal(uat133Checkpoint.afterRefundId, second.refundId);
  assert.deepEqual(beforeRetry, {
    recordedRefundCount: 2,
    totalRefunded: first.amount + second.amount,
    validTicketIds: remainingValidTickets.map((ticket) => ticket.id),
  });
  assert.deepEqual(retry, {
    paymentId,
    ticketId: second.ticketId,
    reference: second.reference,
  });
  assert.deepEqual(afterRetry, { ...beforeRetry, returnedRefundId: second.refundId });
});

test("the second refund expects a final provider confirmation before displaying success", () => {
  const { refunds, uat133Checkpoint } = payments.group;
  const second = refunds.find((refund) => refund.refundId === uat133Checkpoint.afterRefundId);
  assert.equal(second.initialStatus, "PENDING");
  assert.equal(second.status, "SUCCEEDED");
  assert.ok(Date.parse(second.confirmedAt) > Date.parse(second.fundedAt));
  assert.ok(Date.parse(second.confirmedAt) < Date.parse(refunds[2].fundedAt));
  assert.equal(uat133Checkpoint.expectedBuyerStatusBeforeConfirmation, "processing");
  assert.equal(uat133Checkpoint.expectedBuyerStatusAfterConfirmation, "refunded");
});
