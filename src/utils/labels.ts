// 文案映射

export function kindLabel(kind: string): string {
  if (kind === "industry") return "行业";
  if (kind === "concept") return "概念";
  if (kind === "region") return "地域";
  return kind;
}

export function classTone(cls: string): string {
  if (cls.includes("持续走强")) return "core";
  if (cls.includes("逐渐走强")) return "ferment";
  if (cls.includes("脉冲")) return "pulse";
  if (cls.includes("回落")) return "wane";
  return "noise";
}

export function eventTone(kind: string): string {
  switch (kind) {
    case "sealed":
      return "sealed";
    case "broken":
      return "broken";
    case "first_touch":
      return "touched";
    case "enter_top10":
    case "rank_up":
    case "rank_down":
      return "rank";
    case "amount_surge":
      return "amount";
    case "limit_down":
      return "limitdown";
    default:
      return "";
  }
}

export function eventLabel(kind: string): string {
  switch (kind) {
    case "sealed":
      return "封板";
    case "broken":
      return "炸板";
    case "first_touch":
      return "触板";
    case "enter_top10":
      return "进榜";
    case "rank_up":
      return "骤升";
    case "rank_down":
      return "骤降";
    case "amount_surge":
      return "放量";
    default:
      return kind;
  }
}

export function statusTone(s: string): string {
  if (s === "封板") return "up";
  if (s === "触板未封") return "warn";
  if (s === "跌停") return "down";
  return "flat";
}
