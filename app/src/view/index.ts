// Layer: view — presentational React + the typed design vocabulary.
//
// BOUNDARY (dependency-cruiser-enforced): `view/**` imports only domain *types*
// (never domain logic, never the gateway, never `@tanstack/*`). Components are
// pure functions of props; data arrives via `hooks/`. The cva variant vocabulary
// (`view/variants/`) is the typed, React-free design config the change-3
// primitives wear. Primitives themselves land in change 3 (R13: extract on 2nd
// use), so this layer ships ZERO components now — only the vocabulary.
export * from "./variants";
