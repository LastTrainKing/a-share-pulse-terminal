// 板块模糊搜索：中文包含、拼音全拼、首字母、编辑距离 ≤1 容错。

import { pinyin } from "pinyin-pro";

export interface IndexEntry {
  code: string;
  name: string;
  py: string;
  initials: string;
  aliases: string[];
}

function normalize(q: string): string {
  return q.trim().toLowerCase().replace(/\s+/g, "");
}

export function buildIndex(items: { code: string; name: string; aliases?: string[] }[]): IndexEntry[] {
  return items.map((it) => {
    const py = pinyin(it.name, { toneType: "none", type: "array" }).join("").toLowerCase();
    const initials = pinyin(it.name, { toneType: "none", type: "array" })
      .map((s) => s.charAt(0))
      .join("")
      .toLowerCase();
    return { code: it.code, name: it.name, py, initials, aliases: it.aliases ?? [] };
  });
}

function levenshtein(a: string, b: string, max = 1): number {
  if (Math.abs(a.length - b.length) > max) return max + 1;
  const dp: number[] = Array.from({ length: b.length + 1 }, (_, i) => i);
  for (let i = 1; i <= a.length; i++) {
    let prev = dp[0];
    dp[0] = i;
    for (let j = 1; j <= b.length; j++) {
      const tmp = dp[j];
      dp[j] = Math.min(
        dp[j] + 1,
        dp[j - 1] + 1,
        prev + (a[i - 1] === b[j - 1] ? 0 : 1)
      );
      prev = tmp;
    }
  }
  return dp[b.length];
}

/** 返回匹配分数（越高越靠前），0 表示不匹配。 */
export function scoreEntry(e: IndexEntry, rawQuery: string): number {
  const q = normalize(rawQuery);
  if (!q) return 1;
  const isAscii = /^[a-z0-9]+$/.test(q);
  let best = 0;

  if (!isAscii) {
    if (e.name === q) best = Math.max(best, 100);
    else if (e.name.startsWith(q)) best = Math.max(best, 92);
    else if (e.name.includes(q)) best = Math.max(best, 80);
    else if (levenshtein(e.name, q) <= 1) best = Math.max(best, 60);
    else if (e.name.includes(q.slice(0, 1)) && q.length >= 2) best = Math.max(best, 30);
  }

  if (isAscii) {
    if (e.py === q || e.initials === q) best = Math.max(best, 100);
    else if (e.initials.startsWith(q)) best = Math.max(best, 94);
    else if (e.py.startsWith(q)) best = Math.max(best, 90);
    else if (e.initials.includes(q)) best = Math.max(best, 78);
    else if (e.py.includes(q)) best = Math.max(best, 70);
    else if (levenshtein(e.initials, q) <= 1 || levenshtein(e.py, q) <= 1) best = Math.max(best, 50);
  }

  for (const alias of e.aliases) {
    const a = alias.toLowerCase();
    if (a.includes(q)) best = Math.max(best, 85);
  }

  // 代码直接匹配
  if (e.code.toLowerCase().includes(q) || q === e.code.toLowerCase()) best = Math.max(best, 96);
  return best;
}

export function searchSectors(index: IndexEntry[], query: string, limit = 40): string[] {
  if (!query.trim()) return [];
  return index
    .map((e) => ({ code: e.code, score: scoreEntry(e, query), len: e.name.length }))
    .filter((x) => x.score > 0)
    .sort((a, b) => b.score - a.score || a.len - b.len)
    .slice(0, limit)
    .map((x) => x.code);
}
