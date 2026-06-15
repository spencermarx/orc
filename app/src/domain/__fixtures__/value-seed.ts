// FIXTURE SUPPORT — a domain *value* export (not a type). Imported by the
// `view → domain VALUE` negative fixture to prove `view-imports-domain-types-only`
// rejects value (logic) imports while allowing type-only imports. Not part of the
// real build (under __fixtures__).
export const domainValueSeed = "domain-logic" as const;
