// The idempotency-key rule: **a fresh ULID per distinct user intent, reused on
// retry.** A ULID is monotonic-sortable (48-bit ms timestamp) + 80 bits of
// entropy → Crockford base32, 26 chars. The UI mints one key when the user forms
// an intent (clicks "Approve", types a prompt) and re-sends that *same* key on a
// transport retry, so a redelivery applies the command exactly once (the wire
// `Duplicate` outcome). A new intent ⇒ a new key.

import type { IdempotencyKey } from "@orc/protocol";

// Crockford base32 (no I, L, O, U) — the ULID alphabet.
const ENCODING = "0123456789ABCDEFGHJKMNPQRSTVWXYZ";
const TIME_LEN = 10;
const RANDOM_LEN = 16;

/** Encode `value` as `len` Crockford-base32 chars (big-endian, low bits last). */
function encode(value: number, len: number): string {
  let out = "";
  for (let i = len - 1; i >= 0; i--) {
    out = ENCODING[value % 32] + out;
    value = Math.floor(value / 32);
  }
  return out;
}

/** Mint a fresh idempotency key for one user intent (reuse the returned value on retry). */
export function newIdempotencyKey(): IdempotencyKey {
  const time = encode(Date.now(), TIME_LEN);
  const bytes = new Uint8Array(RANDOM_LEN);
  crypto.getRandomValues(bytes);
  let random = "";
  for (let i = 0; i < RANDOM_LEN; i++) {
    random += ENCODING[bytes[i]! % 32];
  }
  return (time + random) as IdempotencyKey;
}

/** Whether a string is a well-formed ULID (26 Crockford-base32 chars). */
export function isIdempotencyKey(value: string): boolean {
  return value.length === TIME_LEN + RANDOM_LEN && [...value].every((c) => ENCODING.includes(c));
}
