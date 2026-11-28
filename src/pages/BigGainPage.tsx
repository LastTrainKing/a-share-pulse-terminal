// 大涨页：阈值内个股、所属行业分组、封板状态

import { useMemo, useState } from "react";
import { DataTable, Pill } from "../components/DataTable";
import { GlassCard } from "../components/GlassCard";
import { JellyButton, Segmented } from "../components/JellyButton";
import { SearchBox } from "../components/SearchBox";
import { usePoll } from "../hooks/usePoll";
import { useAppStore } from "../stores/appStore";
import type { BigGain, StockRow } from "../types";
import { api } from "../utils/api";
import { toCsv } from "../utils/csv";
import { colorOf, fmtAmount, fmtPct } from "../utils/format";
import { statusTone } from "../utils/labels";

type SortKey = "pct" | "amount";

export function BigGainPage() {
  const refreshMs = useAppStore((s) => s.settings?.ui.refreshMs ?? 1000);
  const paused = useAppStore((s) => s.paused);
  const notify = useAppStore((s) => s.notify);
  const [data, setData] = useState<BigGain | null>(null);
  const [group, setGroup] = useState<string>("");
  const [query, setQuery] = useState("");
  const [sort, setSort] = useState<SortKey>("pct");

  const load = async () => {
    try {
      setData(await api.bigGain());
    } catch (e) {
      notify(`大涨列表读取失败：${String(e)}`, "err");
    }
  };
  usePoll(load, Math.max(2500, refreshMs * 2), !paused);

  const rows = useMemo(() => {
    let list = data?.rows ?? [];
    if (group) list = list.filter((r) => r.industry === group);
    if (query.trim()) list = list.filter((r) => r.name.includes(query.trim()) || r.code.includes(query.trim()));
    return [...list].sort((a, b) => (sort === "pct" ? b.pct - a.pct : b.amount - a.amount));
  }, [data, group, query, sort]);

  const exportCsv = async () => {
    const csv = toCsv(
      ["代码", "名称", "现价", "涨幅%", "成交额", "所属行业", "状态", "首封"],
      rows.map((r) => [r.code, r.name, r.price, r.pct, r.amount, r.industry, r.status, r.firstTime])
    );
    try {
      const path = await api.exportCsv("大涨个股.csv", csv);
      notify(`已导出 ${rows.length} 行：${path}`, "ok");
    } catch (e) {
      notify(`导出失败：${String(e)}`, "err");
    }
  };

  return (
    <div className="page">
      <div className="kpi-row">
        <div className="kpi hot">
          <span className="icon">✦</span>
          <div className="meta">
            <span>大涨个股（≥ {data?.threshold ?? 5}%）</span>
            <span className="num up" style={{ fontSize: 24 }}>{data?.count ?? "--"}</span>
          </div>
        </div>
        <div className="kpi violet">
          <span className="icon">▲</span>
          <div className="meta">
            <span>其中封板</span>
            <span className="num" style={{ fontSize: 24, color: "#c4b5fd" }}>{data?.sealedCount ?? "--"}</span>
          </div>
        </div>
        <div className="kpi warn">
          <span className="icon">▦</span>
          <div className="meta">
            <span>涉及行业</span>
            <span className="num" style={{ fontSize: 24, color: "var(--gold)" }}>{data?.groups.length ?? "--"}</span>
          </div>
        </div>
        <div className="kpi cool">
          <span className="icon">≈</span>
          <div className="meta">
            <span>平均涨幅</span>
            <span className="num" style={{ fontSize: 24 }}>
              {rows.length ? fmtPct(rows.reduce((a, b) => a + b.pct, 0) / rows.length, 1) : "--"}
            </span>
          </div>
        </div>
      </div>

      <div className="page-toolbar">
        <div className="groups">
          <button className={`group-chip ${group === "" ? "on" : ""}`} onClick={() => setGroup("")}>
            全部 <em>{data?.count ?? 0}</em>
          </button>
          {(data?.groups ?? []).map((g) => (
            <button key={g.name} className={`group-chip ${group === g.name ? "on" : ""}`} onClick={() => setGroup(g.name)}>
              {g.name} <em>{g.count}</em>
              <span className={`num tiny ${g.pct >= 0 ? "up" : "down"}`}>{fmtPct(g.pct, 1)}</span>
            </button>
          ))}
        </div>
        <SearchBox value={query} onChange={setQuery} width="190px" placeholder="搜索名称 / 代码" />
        <Segmented
          size="sm"
          value={sort}
          onChange={setSort}
          options={[
            { value: "pct", label: "涨幅" },
            { value: "amount", label: "成交额" },
          ]}
        />
        <span className="spacer" />
        <span className="toolbar-note">{rows.length} 只</span>
        <JellyButton size="sm" onClick={exportCsv}>导出 CSV</JellyButton>
      </div>

      <GlassCard className="full-card" title="大涨明细" subtitle="封板状态由涨停价与最高价本地校验" bodyClass="no-pad">
        <DataTable<StockRow>
          rows={rows}
          rowKey={(r) => r.code}
          maxHeight="100%"
          columns={[
            {
              key: "name",
              title: "名称",
              width: "14%",
              render: (r) => <span className="sector-name"><b>{r.name}</b>{r.isSt && <Pill tone="warn">ST</Pill>}</span>,
            },
            { key: "code", title: "代码", width: "70px", render: (r) => <span className="mono dim tiny">{r.code}</span> },
            { key: "price", title: "现价", width: "70px", align: "right", render: (r) => <span className="num">{r.price.toFixed(2)}</span> },
            { key: "pct", title: "涨幅", width: "78px", align: "right", render: (r) => <span className={`num ${colorOf(r.pct)}`}>{fmtPct(r.pct)}</span> },
            { key: "amount", title: "成交额", width: "88px", align: "right", render: (r) => <span className="num muted">{fmtAmount(r.amount)}</span> },
            { key: "industry", title: "所属行业", width: "16%", render: (r) => <span className="tiny muted">{r.industry || "—"}</span> },
            { key: "first", title: "首封", width: "72px", align: "center", render: (r) => <span className="mono tiny">{r.firstTime || "—"}</span> },
            {
              key: "status",
              title: "状态",
              width: "90px",
              align: "center",
              render: (r) => <Pill tone={statusTone(r.status) as "up" | "down" | "warn" | "flat"}>{r.status}</Pill>,
            },
            { key: "lead", title: "涨停价", width: "76px", align: "right", render: (r) => <span className="num dim tiny">{r.limitPrice.toFixed(2)}</span> },
          ]}
        />
      </GlassCard>
    </div>
  );
}
