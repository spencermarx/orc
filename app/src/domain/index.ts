// Layer: domain — the headless, pure-TS core.
//
// BOUNDARY (dependency-cruiser-enforced): `domain/**` MUST NOT import `react`,
// `@tanstack/*`, or `gateway/**`. It is plain TypeScript — branded primitives,
// status→treatment maps, lifecycle/condition logic — testable with zero I/O and
// zero framework coupling. The status→treatment maps that bind wire enums to the
// `--color-*` tokens (via `satisfies Record<Enum, Token>`) land here in change 2.
//
// Seed export so the folder is non-empty and the path alias resolves; populated
// in change 2.

/** A design-token name from the semantic `--color-*` role tier (`styles.css`). */
export type ColorToken = `--color-${string}`;
