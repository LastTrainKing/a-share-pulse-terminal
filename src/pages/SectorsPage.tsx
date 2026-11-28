// 板块页：三类型合并、拼音搜索、排序、自选与 CSV

import { useMemo, useState } from "react";
import { DataTable, Pill, RankMark, StatusBadge } from "../components/DataTable";
import { GlassCard } from "../components/GlassCard";
import { JellyButton, Segmented } from "../components/JellyButton";
import { SearchBox } from "../components/SearchBox";
import { useAppStore } from "../stores/appStore";
import type { SectorView } from "../types";
import { api } from "../utils/api";
import { toCsv } from "../utils/csv";
import { colorOf, fmtAmount, fmtPct } from "../utils/format";
import { buildIndex, searchSectors } from "../utils/pinyin";
import { classTone, kindLabel } from "../utils/labels";
import { usePoll } from "../hooks/usePoll";

type KindFilter = "all" | "industry" | "concept" | "region";
type SortKey = "heat" | "pct" | "surge" | "amount" | "score";

const SORTS: { value: SortKey; label: string }[] = [
  { value: "heat", label: "热度" },
  { value: "pct", label: "涨幅" },
  { value: "surge", label: "异动" },
  { value: "score", label: "综合分" },
  { value: "amount", label: "成交额" },
];

export function SectorsPage() {
  const refreshMs = useAppStore((s) => s.settings?.ui.refreshMs ?? 1000);
  const paused = useAppStore((s) => s.paused);
  const version = useAppStore((s) => s.cockpit?.version ?? 0);
  const watchlist = useAppStore((s) => s.boot?.watchlist ?? []);
  const openSector = useAppStore((s) => s.setSelectedSector);
  const notify = useAppStore((s) => s.notify);
  const refreshBoot = useAppStore((s) => s.refreshBoot);
  const [rows, setRows] = useState<SectorView[]>([]);
  const [kind, setKind] = useState<KindFilter>("all");
  const [sort, setSort] = useState<SortKey>("heat");
  const [query, setQuery] = useState("");
  const [onlyWatch, setOnlyWatch] = useState(false);
  const index = useMemo(() => buildIndex(rows.map((r) => ({ code: r.code, name: r.name }))), [rows]);
  const watchCodes = useMemo(() => new Set(watchlist.map((w) => w.code)), [watchlist]);

  const load = async () => {
    try {
      const [ind, con, reg] = await Promise.all([
        api.sectors("industry"),
        api.sectors("concept"),
        api.sectors("region"),
      ]);
      setRows([...ind, ...con, ...reg]);
    } catch (e) {
      notify(`板块数据读取失败：${String(e)}`, "err");
    }
  };

  usePoll(load, Math.max(3000, refreshMs * 3), !paused);

  const suggestions = useMemo(() => {
    if (!query.trim()) return [];
    const codes = searchSectors(index, query, 8);
    return codes.map((c) => {
      const r = rows.find((x) => x.code === c);
      return { code: c, name: r?.name ?? c };
    });
  }, [index, query, rows]);

  const filtered = useMemo(() => {
    let list = rows;
    if (kind !== "all") list = list.filter((r) => r.kind === kind);
    if (onlyWatch) list = list.filter((r) => watchCodes.has(r.code));
    if (query.trim()) {
      const codes = new Set(searchSectors(index, query, 200));
      list = list.filter((r) => codes.has(r.code));
    }
    return [...list].sort((a, b) => {
      if (sort === "pct") return b.pct - a.pct;
      if (sort === "surge") return b.surge - a.surge;
      if (sort === "amount") return b.amount - a.amount;
      if (sort === "score") return b.score - a.score;
      return b.heat - a.heat;
    });
  }, [rows, kind, onlyWatch, query, index, sort, watchCodes]);

  const toggleWatch = async (r: SectorView) => {
    try {
      if (watchCodes.has(r.code)) {
        await api.removeWatch(r.code);
        notify(`已移出自选：${r.name}`, "warn");
      } else {
        await api.addWatch(r.code, r.name, r.kind);
        notify(`已加入自选：${r.name}`, "ok");
      }
      await refreshBoot();
    } catch (e) {
      notify(`自选操作失败：${String(e)}`, "err");
    }
  };

  const exportAll = async () => {
    const csv = toCsv(
      ["代码", "名称", "类型", "涨幅%", "热度", "热度排名", "综合分", "异动M", "成交额", "上涨", "下跌", "涨停", "大涨", "持续性", "状态", "覆盖"],
      filtered.map((r) => [
        r.code, r.name, kindLabel(r.kind), r.pct, r.heat, r.heatRank, r.score, r.surge,
        r.amount, r.up, r.down, r.limitUp, r.bigGain, r.persistence, r.meta.status, r.coverage,
      ])
    );
    try {
      const path = await api.exportCsv("板块榜单.csv", csv);
      notify(`已导出 ${filtered.length} 行：${path}`, "ok");
    } catch (e) {
      notify(`导出失败：${String(e)}`, "err");
    }
  };

  return (
    <div className="page">
      <div className="page-toolbar">
        <Segmented
          value={kind}
          onChange={setKind}
          options={[
            { value: "all", label: "全部" },
            { value: "industry", label: "行业" },
            { value: "concept", label: "概念" },
            { value: "region", label: "地域" },
          ]}
        />
        <SearchBox
          value={query}
          onChange={setQuery}
          suggestions={suggestions}
          onPick={(code) => {
            setQuery("");
            openSector(code);
          }}
          width="230px"
        />
        <Segmented value={sort} onChange={setSort} options={SORTS} size="sm" />
        <JellyButton size="sm" active={onlyWatch} onClick={() => setOnlyWatch(!onlyWatch)}>
          ★ 只看自选
        </JellyButton>
        <span className="spacer" />
        <span className="toolbar-note">{filtered.length} / {rows.length} 个板块 · v{version}</span>
        <JellyButton size="sm" onClick={exportAll}>导出 CSV</JellyButton>
      </div>

      <GlassCard className="full-card" title="板块全览" subtitle="点击行查看详情；热度与排名为当日横截面" bodyClass="no-pad">
        <DataTable<SectorView>
          rows={filtered}
          rowKey={(r) => r.code}
          onRowClick={(r) => openSector(r.code)}
          maxHeight="100%"
          columns={[
            {
              key: "watch",
              title: "★",
              width: "36px",
              align: "center",
              render: (r) => (
                <button
                  className={`star-btn ${watchCodes.has(r.code) ? "on" : ""}`}
                  onClick={(e) => {
                    e.stopPropagation();
                    void toggleWatch(r);
                  }}
                >
                  ★
                </button>
              ),
            },
            { key: "rank", title: "#", width: "32px", render: (r) => <RankMark rank={r.heatRank} /> },
            {
              key: "name",
              title: "板块",
              width: "17%",
              render: (r) => (
                <span className="sector-name">
                  <span className={`kind-dot ${r.kind === "industry" ? "i" : r.kind === "concept" ? "c" : "r"}`} />
                  <b>{r.name}</b>
                </span>
              ),
            },
            { key: "kind", title: "类型", width: "58px", render: (r) => <span className="tiny dim">{kindLabel(r.kind)}</span> },
            { key: "pct", title: "涨幅", width: "76px", align: "right", render: (r) => <span className={`num ${colorOf(r.pct)}`}>{fmtPct(r.pct)}</span> },
            {
              key: "heat",
              title: "热度",
              width: "96px",
              align: "right",
              render: (r) => (
                <span className="heat-cell">
                  <span className="hv">{r.heat.toFixed(1)}</span>
                  <span className="heat-bar"><i style={{ width: `${Math.min(100, r.heat)}%` }} /></span>
                </span>
              ),
            },
            { key: "score", title: "综合分", width: "62px", align: "right", render: (r) => <span className="num muted">{r.score.toFixed(1)}</span> },
            {
              key: "surge",
              title: "异动",
              width: "58px",
              align: "right",
              render: (r) => <span className={`num ${r.surge > 60 ? "up" : "muted"}`}>{r.surge.toFixed(0)}</span>,
            },
            { key: "amount", title: "成交额", width: "80px", align: "right", render: (r) => <span className="num muted">{fmtAmount(r.amount)}</span> },
            { key: "breadth", title: "涨/跌", width: "66px", align: "center", render: (r) => <span className="num tiny"><span className="up">{r.up}</span>/<span className="down">{r.down}</span></span> },
            { key: "limits", title: "涨停/大涨", width: "76px", align: "center", render: (r) => <span className="num tiny"><span className="up">{r.limitUp}</span>/<span>{r.bigGain}</span></span> },
            {
              key: "persist",
              title: "持续性",
              width: "96px",
              render: (r) => <span className={`class-tag ${classTone(r.persistenceClass)}`}>{r.persistenceClass}</span>,
            },
            { key: "meta", title: "状态", width: "88px", align: "center", render: (r) => <StatusBadge meta={r.meta} /> },
            {
              key: "coverage",
              title: "覆盖",
              width: "62px",
              align: "center",
              render: (r) => <Pill tone={r.coverage === "full" ? "up" : r.coverage === "partial" ? "warn" : "flat"}>{r.coverage}</Pill>,
            },
          ]}
        />
      </GlassCard>
    </div>
  );
}
