import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { checkExceptionBatch } from '../contracts/exceptions/v1/validate.mjs';
const reference = JSON.parse(readFileSync(new URL('../contracts/exceptions/v1/reference.json', import.meta.url), 'utf8'));
test('synthetic exception profile includes commit and bounded relative stack without changing counters', () => {
  assert.deepEqual(checkExceptionBatch(reference), { valid: true });
});
test('application version may be semantic while commit remains an independent source identity', () => {
  const input = structuredClone(reference);
  input.items[0].version = '1.2.3';
  assert.deepEqual(checkExceptionBatch(input), { valid: true });
});
test('private and ambiguous diagnostic payloads fail closed', () => {
  for (const change of [
    b => b.items[0].frames[0].file = '/home/user/private.rs',
    b => b.items[0].frames[0].file = '../secrets.rs',
    b => b.items[0].frames[0].file = 'C:\\private\\file.rs',
    b => b.items[0].frames[0].locals = { password: 'synthetic-secret' },
    b => b.items[0].headers = {},
    b => b.items[0].commit = 'not-a-commit',
    b => delete b.items[0].commit,
    b => b.items[0].request_id = 'private-user@example.test',
    b => b.items[0].frames = Array(25).fill(b.items[0].frames[0]),
    b => b.items = Array(101).fill(b.items[0]),
  ]) {
    const input = structuredClone(reference); change(input);
    assert.equal(checkExceptionBatch(input).valid, false);
  }
});
