// ECharts 选项构造：全部图表共享玻璃暗色视觉。

import type { EChartsOption } from "echarts";
import type { BumpPoint, MarketMinute, MinutePoint, RankRow, SectorView } from "../types";

export const UP = "#ff4d6d";
export const DOWN = "#16c784";
export const CYAN = "#22d3ee";
export const VIOLET = "#8b5cf6";
export const GOLD = "#f5c451";
const TEXT = "rgba(226,232,240,0.62)";
const GRID = "rgba(148,163,184,0.10)";

function base(): EChartsOption {
  return {
    backgroundColor: "transparent",
    animationDuration: 500,
    animationEasing: "cubicOut",
    textStyle: { color: TEXT, fontFamily: "inherit" },
    grid: { left: 44, right: 18, top: 26, bottom: 26 },
    tooltip: {
      trigger: "axis",
      backgroundColor: "rgba(9,13,24,0.92)",
      borderColor: "rgba(255,255,255,0.10)",
      textStyle: { color: "#e2e8f0", fontSize: 12 },
      axisPointer: { type: "line", lineStyle: { color: "rgba(148,163,184,0.3)" } },
    },
  };
}

function xAxisOf(categories: string[]) {
  return {
    type: "category" as const,
    data: categories,
    boundaryGap: false,
    axisLine: { lineStyle: { color: GRID } },
    axisTick: { show: false },
    axisLabel: { color: TEXT, fontSize: 10, interval: "auto" },
  };
}

function yAxisOf(formatter?: string) {
  return {
    type: "value" as const,
    axisLine: { show: false },
    splitLine: { lineStyle: { color: GRID } },
    axisLabel: { color: TEXT, fontSize: 10, formatter },
  };
}

export function pctColor(pct: number, alpha = 1): string {
  if (pct > 0) {
    const a = 0.32 + Math.min(pct / 15, 1) * 0.55;
    return `rgba(255,77,109,${(a * alpha).toFixed(3)})`;
  }
  if (pct < 0) {
    const a = 0.32 + Math.min(-pct / 15, 1) * 0.5;
    return `rgba(22,199,132,${(a * alpha).toFixed(3)})`;
  }
  return `rgba(120,132,150,${(0.35 * alpha).toFixed(3)})`;
}

/** 板块指标曲线：热度 H / 涨幅分 P / 综合分 S / 异动 M */
export function sectorLineOption(points: MinutePoint[]): EChartsOption {
  const cats = points.map((p) => p.minute);
  const opt = base();
  return {
    ...opt,
    legend: {
      top: 0,
      right: 0,
      itemWidth: 8,
      itemHeight: 8,
      textStyle: { color: TEXT, fontSize: 10 },
    },
    xAxis: xAxisOf(cats),
    yAxis: yAxisOf(),
    series: [
      { name: "热度 H", type: "line", data: points.map((p) => p.heat), showSymbol: false, smooth: true, lineStyle: { width: 2, color: CYAN }, areaStyle: { color: "rgba(34,211,238,0.18)" } },
      { name: "涨幅分 P", type: "line", data: points.map((p) => p.pctScore), showSymbol: false, smooth: true, lineStyle: { width: 1.5, color: UP } },
      { name: "综合分 S", type: "line", data: points.map((p) => p.score), showSymbol: false, smooth: true, lineStyle: { width: 1.5, color: GOLD } },
      { name: "异动 M", type: "line", data: points.map((p) => p.surge), showSymbol: false, smooth: true, lineStyle: { width: 1.5, color: VIOLET } },
    ],
  };
}

/** 市场宽度：上涨/下跌家数柱 + 涨停线 */
export function breadthOption(series: MarketMinute[]): EChartsOption {
  const cats = series.map((s) => s.minute);
  const opt = base();
  return {
    ...opt,
    legend: { top: 0, right: 0, itemWidth: 8, itemHeight: 8, textStyle: { color: TEXT, fontSize: 10 } },
    xAxis: xAxisOf(cats),
    yAxis: [
      yAxisOf(),
      { ...yAxisOf(), show: true, splitLine: { show: false }, axisLabel: { color: TEXT, fontSize: 10 } },
    ],
    series: [
      { name: "上涨", type: "bar", stack: "b", data: series.map((s) => s.up), itemStyle: { color: "rgba(255,77,109,0.55)" }, barMaxWidth: 6 },
      { name: "下跌", type: "bar", stack: "b", data: series.map((s) => -s.down), itemStyle: { color: "rgba(22,199,132,0.55)" }, barMaxWidth: 6 },
      { name: "涨停", type: "line", yAxisIndex: 1, data: series.map((s) => s.limitUp), showSymbol: series.length === 1, symbolSize: 6, lineStyle: { color: GOLD, width: 1.6 } },
    ],
  };
}

/** 矩形树图：面积=成交额/热度/异动，颜色=涨跌幅 */
export function treemapOption(
  rows: (RankRow | SectorView)[],
  metric: "amount" | "heat" | "surge"
): EChartsOption {
  const data = rows.map((r) => {
    const value = metric === "amount" ? Number(r.amount) : metric === "heat" ? Number(r.heat) : Number(r.surge);
    return {
      name: `${r.name}\n${r.pct >= 0 ? "+" : ""}${r.pct.toFixed(2)}%`,
      value: Math.max(value, 0.01),
      itemStyle: {
        color: pctColor(r.pct),
        borderColor: "rgba(10,14,24,0.9)",
        borderWidth: 2,
        borderRadius: 6,
        shadowBlur: 12,
        shadowColor: "rgba(0,0,0,0.35)",
      },
    };
  });
  return {
    backgroundColor: "transparent",
    tooltip: {
      backgroundColor: "rgba(9,13,24,0.92)",
      borderColor: "rgba(255,255,255,0.10)",
      textStyle: { color: "#e2e8f0", fontSize: 12 },
    },
    series: [
      {
        type: "treemap",
        roam: false,
        nodeClick: false,
        breadcrumb: { show: false },
        width: "100%",
        height: "100%",
        top: 0,
        left: 0,
        right: 0,
        bottom: 0,
        label: {
          show: true,
          color: "rgba(255,255,255,0.92)",
          fontSize: 11,
          lineHeight: 15,
          formatter: (p: { name?: string }) => p.name ?? "",
        },
        upperLabel: { show: false },
        itemStyle: { gapWidth: 2 },
        data,
      },
    ],
  };
}

/** 排名时间轴（bump chart）：y 轴反向，1 名在最上方 */
export function bumpOption(points: BumpPoint[]): EChartsOption {
  const cats = points.map((p) => p.minute);
  const latest = points[points.length - 1]?.rows ?? [];
  const codes = latest.map((r) => r.code);
  const names = new Map<string, string>();
  points.forEach((p) => p.rows.forEach((r) => names.set(r.code, r.name)));
  const palette = [CYAN, GOLD, UP, VIOLET, "#4ade80", "#f97316", "#38bdf8", "#e879f9"];
  return {
    ...base(),
    grid: { left: 34, right: 14, top: 12, bottom: 22 },
    tooltip: {
      trigger: "axis",
      backgroundColor: "rgba(9,13,24,0.92)",
      borderColor: "rgba(255,255,255,0.10)",
      textStyle: { color: "#e2e8f0", fontSize: 12 },
    },
    xAxis: { ...xAxisOf(cats), boundaryGap: false },
    yAxis: {
      type: "value",
      inverse: true,
      min: 1,
      max: 12,
      interval: 1,
      axisLabel: { color: TEXT, fontSize: 10, formatter: (v: number) => `#${v}` },
      splitLine: { lineStyle: { color: GRID } },
    },
    series: codes.map((code, i) => ({
      name: names.get(code) ?? code,
      type: "line",
      data: points.map((p) => {
        const row = p.rows.find((r) => r.code === code);
        return row ? row.rank : null;
      }),
      connectNulls: true,
      showSymbol: true,
      symbolSize: 6,
      smooth: 0.35,
      lineStyle: { width: 2, color: palette[i % palette.length], opacity: 0.9 },
      itemStyle: { color: palette[i % palette.length] },
      endLabel: {
        show: true,
        formatter: () => names.get(code) ?? code,
        color: "rgba(226,232,240,0.85)",
        fontSize: 10,
      },
    })),
  };
}

/** 横向条形：5 分钟异动 */
export function surgeBarOption(rows: SectorView[]): EChartsOption {
  const items = rows.slice(0, 15).slice().reverse();
  return {
    ...base(),
    grid: { left: 78, right: 40, top: 6, bottom: 6 },
    xAxis: { type: "value", splitLine: { lineStyle: { color: GRID } }, axisLabel: { color: TEXT, fontSize: 10 } },
    yAxis: {
      type: "category",
      data: items.map((r) => r.name),
      axisLine: { show: false },
      axisTick: { show: false },
      axisLabel: { color: "rgba(226,232,240,0.8)", fontSize: 11 },
    },
    series: [
      {
        type: "bar",
        data: items.map((r) => ({
          value: Number(r.surge.toFixed(1)),
          itemStyle: {
            color: r.surge > 60 ? "rgba(255,77,109,0.85)" : "rgba(34,211,238,0.55)",
            borderRadius: [0, 8, 8, 0],
          },
        })),
        barWidth: 12,
        label: { show: true, position: "right", color: "rgba(226,232,240,0.8)", fontSize: 10, formatter: "{c}" },
      },
    ],
  };
}
