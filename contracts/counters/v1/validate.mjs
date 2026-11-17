import Ajv2020 from "ajv/dist/2020.js";
import addFormats from "ajv-formats";
import { readFileSync } from "node:fs";

const schema = JSON.parse(
  readFileSync(new URL("./batch.schema.json", import.meta.url), "utf8"),
);
const validator = new Ajv2020({ strict: true, allErrors: true });
addFormats(validator);
const validateShape = validator.compile(schema);

/** Reference conformance checker for tooling. Never returns payloads or input values in errors. */
export function checkCounterBatch(payload, nowMilliseconds) {
  if (!validateShape(payload)) return { valid: false, code: "invalid_shape" };
  if (!Number.isFinite(nowMilliseconds))
    return { valid: false, code: "invalid_reference_clock" };
  if (Buffer.byteLength(JSON.stringify(payload), "utf8") > 1_048_576)
    return { valid: false, code: "batch_too_large" };
  for (const item of payload.items) {
    // Date.parse truncates sub-millisecond fractions. Reject them before parsing.
    const minuteStamp = /T\d{2}:\d{2}:00(?:\.0+)?(?:Z|[+-]\d{2}:\d{2})$/i;
    if (
      !minuteStamp.test(item.interval_start) ||
      !minuteStamp.test(item.interval_end)
    )
      return { valid: false, code: "invalid_minute_interval" };
    const start = Date.parse(item.interval_start);
    const end = Date.parse(item.interval_end);
    if (
      !Number.isFinite(start) ||
      !Number.isFinite(end) ||
      start % 60_000 !== 0 ||
      end - start !== 60_000
    )
      return { valid: false, code: "invalid_minute_interval" };
    if (end > nowMilliseconds)
      return { valid: false, code: "incomplete_minute" };
  }
  return { valid: true };
}
