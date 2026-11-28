// 通用数据表格、涨跌箭头、状态徽章

import type { ReactNode } from "react";
import { statusLabel } from "../utils/format";
import type { Meta } from "../types";

export interface Column<T> {
  key: string;
  title: ReactNode;
  width?: string;
  align?: "left" | "right" | "center";
  render: (row: T, index: number) => ReactNode;
  className?: string;
}

export function DataTable<T>(props: {
  columns: Column<T>[];
  rows: T[];
  rowKey: (row: T, index: number) => string;
  onRowClick?: (row: T) => void;
  empty?: string;
  dense?: boolean;
  maxHeight?: string;
}) {
  const { columns, rows, rowKey, onRowClick, empty, dense, maxHeight } = props;
  return (
    <div className={`table-wrap ${dense ? "dense" : ""}`} style={{ maxHeight }}>
      <table className="data-table">
        <colgroup>
          {columns.map((c) => (
            <col key={c.key} style={{ width: c.width }} />
          ))}
        </colgroup>
        <thead>
          <tr>
            {columns.map((c) => (
              <th key={c.key} className={`${c.align ?? "left"} ${c.className ?? ""}`}>
                {c.title}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {rows.length === 0 && (
            <tr>
              <td colSpan={columns.length} className="empty-cell">
                {empty ?? "暂无数据"}
              </td>
            </tr>
          )}
          {rows.map((row, i) => (
            <tr
              key={rowKey(row, i)}
              onClick={onRowClick ? () => onRowClick(row) : undefined}
              className={onRowClick ? "clickable" : ""}
            >
              {columns.map((c) => (
                <td key={c.key} className={`${c.align ?? "left"} ${c.className ?? ""}`}>
                  {c.render(row, i)}
                </td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

export function Delta(props: { value: number; suffix?: string }) {
  const { value } = props;
  if (!value) return <span className="delta flat">—</span>;
  return (
    <span className={`delta ${value > 0 ? "up" : "down"}`}>
      {value > 0 ? "▲" : "▼"}
      {Math.abs(value)}
    </span>
  );
}

export function RankMark(props: { rank: number }) {
  const { rank } = props;
  return <span className={`rank-mark r${rank <= 3 ? rank : "n"}`}>{rank}</span>;
}

export function StatusBadge(props: { meta?: Meta; label?: string }) {
  const status = props.meta?.status ?? "live";
  return (
    <span className={`status-badge ${status}`} title={props.meta ? `数据年龄 ${Math.round(props.meta.ageMs / 1000)}s` : undefined}>
      <i />
      {props.label ?? statusLabel(status)}
    </span>
  );
}

export function Pill(props: { tone?: "up" | "down" | "flat" | "accent" | "warn"; children: ReactNode }) {
  return <span className={`pill ${props.tone ?? "flat"}`}>{props.children}</span>;
}
