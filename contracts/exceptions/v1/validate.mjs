import Ajv2020 from 'ajv/dist/2020.js';
import addFormats from 'ajv-formats';
import { readFileSync } from 'node:fs';
const ajv = new Ajv2020({ strict: true, allErrors: true });
addFormats(ajv);
const validate = ajv.compile(JSON.parse(readFileSync(new URL('./batch.schema.json', import.meta.url), 'utf8')));
/** Producer profile checker. Never returns payload values or raw validation errors. */
export function checkExceptionBatch(payload) {
  if (!validate(payload)) return { valid: false, code: 'invalid_exception_shape' };
  if (Buffer.byteLength(JSON.stringify(payload), 'utf8') > 1_048_576) return { valid: false, code: 'batch_too_large' };
  for (const event of payload.items) {
    if (event.version !== event.commit) return { valid: false, code: 'release_mismatch' };
    for (const frame of event.frames) {
      if (frame.file.split('/').some(part => !part || part === '.' || part === '..'))
        return { valid: false, code: 'invalid_repository_path' };
    }
  }
  return { valid: true };
}
