import { describe, expect, it } from "vitest";
import { colorOf, fmtAmount, fmtPct } from "./format";
import { buildIndex, searchSectors, scoreEntry } from "./pinyin";
import { toCsv } from "./csv";

describe("format", () => {
  it("formats percent with sign", () => {
    expect(fmtPct(3.73)).toBe("+3.73%");
    expect(fmtPct(-1.2)).toBe("-1.20%");
    expect(fmtPct(null)).toBe("--");
  });

  it("formats amount units", () => {
    expect(fmtAmount(2.35e12)).toBe("2.35万亿");
    expect(fmtAmount(3.2e8)).toBe("3.20亿");
    expect(fmtAmount(0)).toBe("--");
  });

  it("maps colors", () => {
    expect(colorOf(1)).toBe("up");
    expect(colorOf(-1)).toBe("down");
    expect(colorOf(0)).toBe("flat");
  });
});

describe("pinyin search", () => {
  const index = buildIndex([
    { code: "BK0475", name: "银行" },
    { code: "BK0816", name: "冰雪经济" },
    { code: "BK0428", name: "电力行业" },
  ]);

  it("matches chinese and initials", () => {
    expect(searchSectors(index, "银行")).toEqual(["BK0475"]);
    expect(searchSectors(index, "bxjj")).toContain("BK0816");
    expect(searchSectors(index, "yinhang")).toContain("BK0475");
  });

  it("tolerates one typo", () => {
    const e = index[0];
    expect(scoreEntry(e, "yinhang")).toBeGreaterThan(0);
  });
});

describe("csv", () => {
  it("escapes commas and quotes", () => {
    const csv = toCsv(["name", "value"], [['a,"b"', 2]]);
    expect(csv.startsWith("\uFEFF")).toBe(true);
    expect(csv).toContain('"a,""b"""');
  });
});
