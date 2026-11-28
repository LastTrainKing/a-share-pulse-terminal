// 涨停专题：封板 / 炸板 / 连板阶梯 / 封单 / 首封时间

import { useMemo, useState } from "react";
import { DataTable, Pill } from "../components/DataTable";
import { GlassCard } from "../components/GlassCard";
import { JellyButton, Segmented } from "../components/JellyButton";
import { SearchBox } from "../components/SearchBox";
import { usePoll } from "../hooks/usePoll";
import { useAppStore } from "../stores/appStore";
import type { StockRow, Topics } from "../types";
import { api } from "../utils/api";
import { toCsv } from "../utils/csv";
import { colorOf, fmtAmount, fmtPct } from "../utils/format";
import { statusTone } from "../utils/labels";

type Tab = "sealed" | "broken";

export function LimitUpPage() {
  const refreshMs = useAppStore((s) => s.settings?.ui.refreshMs ?? 1000);
  const paused = useAppStore((s) => s.paused);
  const notify = useAppStore((s) => s.notify);
  const [topics, setTopics] = useState<Topics | null>(null);
  const [tab, setTab] = useState<Tab>("sealed");
  const [query, setQuery] = useState("");

  const load = async () => {
    try {
      setTopics(await api.topics());
    } catch (e) {
      notify(`涨停池读取失败：${String(e)}`, "err");
    }
  };
  usePoll(load, Math.max(2500, refreshMs * 2), !paused);

  const list = tab === "sealed" ? topics?.sealed ?? [] : topics?.broken ?? [];

  const filtered = useMemo(() => {
    const q = query.trim();
    const base = q ? list.filter((s) => s.name.includes(q) || s.code.includes(q)) : list;
    return [...base].sort((a, b) => {
      if (tab === "sealed") {
        if (b.consecutive !== a.consecutive) return b.consecutive - a.consecutive;
        return (a.firstTime || "99").localeCompare(b.firstTime || "99");
      }
      return b.openCount - a.openCount;
    });
  }, [list, query, tab]);

  const ladder = useMemo(() => {
    const sealed = topics?.sealed ?? [];
    const groups = new Map<number, StockRow[]>();
    sealed.forEach((s) => {
      const lv = Math.max(1, s.consecutive || 1);
      const arr = groups.get(lv) ?? [];
      arr.push(s);
      groups.set(lv, arr);
    });
    return [...groups.entries()].sort((a, b) => b[0] - a[0]).slice(0, 6);
  }, [topics]);

  const exportCsv = async () => {
    const csv = toCsv(
      ["代码", "名称", "现价", "涨幅%", "首封", "最后封", "开板次数", "封单(元)", "连板", "行业", "状态"],
      filtered.map((r) => [r.code, r.name, r.price, r.pct, r.firstTime, r.lastTime, r.openCount, r.sealFund, r.consecutive, r.industry, r.status])
    );
    try {
      const path = await api.exportCsv(tab === "sealed" ? "涨停池.csv" : "炸板池.csv", csv);
      notify(`已导出：${path}`, "ok");
    } catch (e) {
      notify(`导出失败：${String(e)}`, "err");
    }
  };

  return (
    <div className="page">
      <div className="kpi-row">
        <div className="kpi hot">
          <span className="icon">▲</span>
          <div className="meta">
            <span>封板家数</span>
            <span className="num up" style={{ fontSize: 24 }}>{topics?.sealedCount ?? "--"}</span>
          </div>
        </div>
        <div className="kpi warn">
          <span className="icon">◇</span>
          <div className="meta">
            <span>炸板家数</span>
            <span className="num" style={{ fontSize: 24, color: "var(--gold)" }}>{topics?.brokenCount ?? "--"}</span>
          </div>
        </div>
        <div className="kpi violet">
          <span className="icon">◈</span>
          <div className="meta">
            <span>触板合计</span>
            <span className="num" style={{ fontSize: 24, color: "#c4b5fd" }}>{topics?.touchedCount ?? "--"}</span>
          </div>
        </div>
        <div className="kpi cool">
          <span className="icon">▼</span>
          <div className="meta">
            <span>跌停家数</span>
            <span className="num down" style={{ fontSize: 24 }}>{topics?.limitDownCount ?? "--"}</span>
          </div>
        </div>
      </div>

      <div className="page-toolbar">
        <Segmented
          value={tab}
          onChange={setTab}
          options={[
            { value: "sealed", label: `封板 ${topics?.sealedCount ?? 0}` },
            { value: "broken", label: `炸板 ${topics?.brokenCount ?? 0}` },
          ]}
        />
        <SearchBox value={query} onChange={setQuery} width="200px" placeholder="搜索股票名称 / 代码" />
        <span className="spacer" />
        <span className="toolbar-note">
          触板 = 封板 ∪ 炸板（东方财富无独立触板池，本地并集推导）
        </span>
        <JellyButton size="sm" onClick={exportCsv}>导出 CSV</JellyButton>
      </div>

      {tab === "sealed" && ladder.length > 0 && (
        <GlassCard title="连板阶梯" subtitle="按连板高度分组，最高板在最左" className="ladder-card">
          <div className="ladder">
            {ladder.map(([lv, stocks]) => (
              <div className="ladder-col" key={lv}>
                <h4>
                  <span>{lv > 1 ? `${lv} 连板` : "首板"}</span>
                  <span>{stocks.length}</span>
                </h4>
                {stocks.slice(0, 8).map((s) => (
                  <div className="ladder-stock" key={s.code} title={`${s.name} ${s.code}`}>
                    <span style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>{s.name}</span>
                    <span className="pct">{fmtPct(s.pct, 1)}</span>
                  </div>
                ))}
                {stocks.length > 8 && <span className="tiny dim" style={{ paddingLeft: 6 }}>…另 {stocks.length - 8} 只</span>}
              </div>
            ))}
          </div>
        </GlassCard>
      )}

      <GlassCard
        className="full-card"
        title={tab === "sealed" ? "封板明细" : "炸板明细"}
        subtitle={tab === "sealed" ? "首封时间升序 · 连板高度优先" : "按开板次数排序"}
        bodyClass="no-pad"
      >
        <DataTable<StockRow>
          rows={filtered}
          rowKey={(r) => r.code}
          maxHeight="100%"
          columns={[
            {
              key: "name",
              title: "名称",
              width: "13%",
              render: (r) => <span className="sector-name"><b>{r.name}</b>{r.isSt && <Pill tone="warn">ST</Pill>}</span>,
            },
            { key: "code", title: "代码", width: "68px", render: (r) => <span className="mono dim tiny">{r.code}</span> },
            { key: "price", title: "现价", width: "66px", align: "right", render: (r) => <span className="num">{r.price.toFixed(2)}</span> },
            { key: "pct", title: "涨幅", width: "72px", align: "right", render: (r) => <span className={`num ${colorOf(r.pct)}`}>{fmtPct(r.pct)}</span> },
            { key: "first", title: "首封", width: "68px", align: "center", render: (r) => <span className="mono tiny">{r.firstTime || "—"}</span> },
            { key: "last", title: "最后封", width: "72px", align: "center", render: (r) => <span className="mono tiny">{r.lastTime || "—"}</span> },
            { key: "open", title: "开板", width: "52px", align: "center", render: (r) => <span className={`num tiny ${r.openCount > 0 ? "flat" : "dim"}`}>{r.openCount}</span> },
            { key: "fund", title: "封单", width: "82px", align: "right", render: (r) => <span className="num muted">{r.sealFund ? fmtAmount(r.sealFund) : "—"}</span> },
            { key: "lbc", title: "连板", width: "58px", align: "center", render: (r) => <Pill tone={r.consecutive > 2 ? "up" : "flat"}>{r.consecutive > 1 ? `${r.consecutive}板` : "首板"}</Pill> },
            { key: "stat", title: "统计", width: "80px", align: "center", render: (r) => <span className="tiny dim">{r.stat || "—"}</span> },
            { key: "industry", title: "行业", width: "13%", render: (r) => <span className="tiny muted">{r.industry || "—"}</span> },
            { key: "status", title: "状态", width: "86px", align: "center", render: (r) => <Pill tone={statusTone(r.status) as "up" | "down" | "warn" | "flat"}>{r.status}</Pill> },
          ]}
        />
      </GlassCard>
    </div>
  );
}
