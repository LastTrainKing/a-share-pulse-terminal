// 数字、时间、涨跌格式化。

export function fmtPct(v: number | null | undefined, digits = 2): string {
  if (v === null || v === undefined || Number.isNaN(v)) return "--";
  const s = v > 0 ? "+" : "";
  return `${s}${v.toFixed(digits)}%`;
}

export function fmtNum(v: number | null | undefined, digits = 2): string {
  if (v === null || v === undefined || Number.isNaN(v)) return "--";
  return v.toLocaleString("zh-CN", {
    minimumFractionDigits: digits,
    maximumFractionDigits: digits,
  });
}

/** 金额：亿 / 万 */
export function fmtAmount(v: number | null | undefined): string {
  if (!v || Number.isNaN(v)) return "--";
  const abs = Math.abs(v);
  if (abs >= 1e12) return `${(v / 1e12).toFixed(2)}万亿`;
  if (abs >= 1e8) return `${(v / 1e8).toFixed(2)}亿`;
  if (abs >= 1e4) return `${(v / 1e4).toFixed(0)}万`;
  return v.toFixed(0);
}

export function fmtFlow(v: number | null | undefined): string {
  if (v === null || v === undefined || Number.isNaN(v)) return "—";
  const s = v > 0 ? "+" : "";
  return s + fmtAmount(v);
}

export function colorOf(v: number | null | undefined): string {
  if (v === null || v === undefined || Number.isNaN(v) || v === 0) return "flat";
  return v > 0 ? "up" : "down";
}

export function fmtTime(ms: number | null | undefined): string {
  if (!ms) return "--:--:--";
  const d = new Date(ms);
  return d.toLocaleTimeString("zh-CN", { hour12: false });
}

export function fmtDateTime(ms: number | null | undefined): string {
  if (!ms) return "--";
  const d = new Date(ms);
  return `${d.toLocaleDateString("zh-CN")} ${d.toLocaleTimeString("zh-CN", { hour12: false })}`;
}

export function fmtAge(ms: number): string {
  if (!ms || ms < 0) return "0s";
  if (ms < 1000) return `${Math.round(ms)}ms`;
  if (ms < 60_000) return `${Math.round(ms / 1000)}s`;
  return `${Math.round(ms / 60_000)}min`;
}

export function statusLabel(s: string): string {
  switch (s) {
    case "live":
      return "实时";
    case "delayed":
      return "延迟";
    case "closed":
      return "收盘快照";
    case "stale":
      return "陈旧";
    case "estimated":
      return "估算";
    default:
      return s;
  }
}

export function phaseTone(phase: string): "live" | "warn" | "idle" {
  if (phase === "morning" || phase === "afternoon") return "live";
  if (phase === "auction" || phase === "lunch" || phase === "preopen") return "warn";
  return "idle";
}
