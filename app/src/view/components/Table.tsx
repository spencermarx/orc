// `Table` — a generic columnar table (Goal History, per-project caps). Rows are
// separated by HAIRLINE SEAMS, never hard dividers (the anti-slop "seams not
// borders"): a single faint `border-seam` under each row, no vertical rules, no
// zebra fill. Props-only and generic over the row type; the cell renderers are the
// consumer's. A real `<table>` gives `table`/`row`/`cell` roles for free.

import type { ReactNode } from "react";

import { cn } from "../cn";
import { Text } from "./Text";

/** Horizontal cell alignment (shared by the column spec + the private helper). */
export type ColumnAlign = "left" | "right" | "center";

export type TableColumn<R> = {
  /** Stable column id. */
  readonly key: string;
  /** Header content (usually a short label). */
  readonly header: ReactNode;
  /** Cell renderer for a row. */
  readonly cell: (row: R) => ReactNode;
  /** Horizontal alignment (default `left`). */
  readonly align?: ColumnAlign;
  readonly className?: string;
};

export type TableProps<R> = {
  readonly columns: readonly TableColumn<R>[];
  readonly rows: readonly R[];
  /** Stable key per row. */
  readonly getRowKey: (row: R, index: number) => string;
  /** Shown in place of the body when there are no rows. */
  readonly empty?: ReactNode;
  /** Accessible table caption (visually hidden). */
  readonly caption?: string;
  readonly className?: string;
};

const alignClass = (align: ColumnAlign | undefined) =>
  align === "right" ? "text-right" : align === "center" ? "text-center" : "text-left";

export function Table<R>({ columns, rows, getRowKey, empty = "Nothing yet", caption, className }: TableProps<R>) {
  return (
    <table className={cn("w-full border-collapse", className)}>
      {caption && <caption className="sr-only">{caption}</caption>}
      <thead>
        <tr className="border-b border-seam-strong">
          {columns.map((col) => (
            <th key={col.key} scope="col" className={cn("px-3 py-2", alignClass(col.align), col.className)}>
              <Text variant="eyebrow">{col.header}</Text>
            </th>
          ))}
        </tr>
      </thead>
      <tbody>
        {rows.length === 0 ? (
          <tr>
            <td colSpan={columns.length} className="px-3 py-6 text-center">
              <Text variant="meta">{empty}</Text>
            </td>
          </tr>
        ) : (
          rows.map((row, index) => (
            // The seam-only row separator — a hairline under each row, no other rule.
            <tr key={getRowKey(row, index)} className="border-b border-seam last:border-b-0">
              {columns.map((col) => (
                <td key={col.key} className={cn("px-3 py-2 text-ui text-ink-secondary", alignClass(col.align), col.className)}>
                  {col.cell(row)}
                </td>
              ))}
            </tr>
          ))
        )}
      </tbody>
    </table>
  );
}
