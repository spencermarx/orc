// Layer: gateway — the anti-corruption boundary.
//
// BOUNDARY (dependency-cruiser-enforced): `gateway/**` is the SOLE importer of
// `@orc/protocol` *values* (type-only imports of the wire vocabulary are allowed
// anywhere). The gateway folds Snapshot + Delta with `Seq` gap-detection and
// brands chrome labels (the Fantastical relabel map) — landing in change 2.
//
// Seed export so the folder is non-empty and the path alias resolves; populated
// in change 2. The walking-skeleton's `ws-client.ts`/`useDaemon.ts` (type-only
// protocol consumers) are replaced wholesale by this layer in change 2.
export const GATEWAY_LAYER = "gateway" as const;
