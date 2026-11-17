import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { checkCounterBatch } from "../contracts/counters/v1/validate.mjs";

const reference = JSON.parse(
  readFileSync(
    new URL("../contracts/counters/v1/reference.json", import.meta.url),
    "utf8",
  ),
);
const clock = Date.parse("2026-11-17T12:02:00Z");
const changed = (modify) => {
  const value = structuredClone(reference);
  modify(value);
  return value;
};

const cases = JSON.parse(
  readFileSync(
    new URL("../contracts/counters/v1/cases.json", import.meta.url),
    "utf8",
  ),
);
for (const item of cases) {
  test(`portable conformance: ${item.name}`, () => {
    assert.equal(
      checkCounterBatch(item.payload, Date.parse(item.now)).valid,
      item.valid,
    );
  });
}

test("the authoritative golden batch conforms without mutation", () => {
  const before = JSON.stringify(reference);
  assert.deepEqual(checkCounterBatch(reference, clock), { valid: true });
  assert.equal(JSON.stringify(reference), before);
});

test("legacy omitted defaults and equivalent UTC offsets remain compatible", () => {
  const input = changed((batch) => {
    delete batch.schema_version;
    delete batch.items[0].version;
    delete batch.items[0].instance;
    delete batch.items[0].warnings;
    batch.items[0].interval_start = "2026-11-17T09:00:00-03:00";
    batch.items[0].interval_end = "2026-11-17T09:01:00-03:00";
  });
  assert.deepEqual(checkCounterBatch(input, clock), { valid: true });
  assert.equal(input.items[0].warnings, undefined);
});

test("shape rejects versions unknown fields empty batches invalid counts and oversized labels", () => {
  for (const mutate of [
    (b) => (b.schema_version = "2"),
    (b) => (b.items = []),
    (b) => (b.items = Array(101).fill(b.items[0])),
    (b) => (b.application_id = "caller-supplied"),
    (b) => (b.items[0].message = "private content"),
    (b) => (b.items[0].succeeded = -1),
    (b) => (b.items[0].failed = 1.5),
    (b) => (b.items[0].succeeded = true),
    (b) => (b.items[0].failed = "1"),
    (b) => (b.items[0].warnings = 1_000_000_001),
    (b) => (b.items[0].service = "x".repeat(121)),
    (b) => (b.items[0].environment = "x".repeat(81)),
    (b) => (b.items[0].operation = "x".repeat(201)),
    (b) => (b.items[0].interval_start = "2026-11-17T12:00:00"),
  ])
    assert.equal(checkCounterBatch(changed(mutate), clock).valid, false);
});

test("minute rules reject incomplete misaligned and nonminute intervals", () => {
  for (const mutate of [
    (b) => (b.items[0].interval_start = "2026-11-17T12:00:01Z"),
    (b) => (b.items[0].interval_end = "2026-11-17T12:01:01Z"),
    (b) => (b.items[0].interval_start = "2026-11-17T12:00:00.0001Z"),
    (b) => (b.items[0].interval_end = "2026-11-17T12:01:00.0001Z"),
    (b) => {
      b.items[0].interval_start = "2026-11-17T12:02:00Z";
      b.items[0].interval_end = "2026-11-17T12:03:00Z";
    },
  ])
    assert.equal(checkCounterBatch(changed(mutate), clock).valid, false);
});

test("warnings overlap outcomes and the count ceiling is inclusive", () => {
  assert.equal(
    checkCounterBatch(
      changed((b) => {
        b.items[0].warnings = 1_000_000_000;
        b.items[0].succeeded = 1_000_000_000;
      }),
      clock,
    ).valid,
    true,
  );
  assert.equal(
    checkCounterBatch(
      changed((b) => {
        b.items[0].succeeded = 0;
        b.items[0].failed = 0;
        b.items[0].warnings = 1;
      }),
      clock,
    ).valid,
    true,
  );
  assert.equal(checkCounterBatch(reference, Number.NaN).valid, false);
});
