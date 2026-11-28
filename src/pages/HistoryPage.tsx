// 历史回放：交易日、分钟滑块、板块快照、涨停池、事件

import { useEffect, useState } from "react";
import { EChart } from "../charts/EChart";
import { breadthOption } from "../charts/options";
import { DataTable, Pill, RankMark } from "../components/DataTable";
import { GlassCard } from "../components/GlassCard";
import { Segmented } from "../components/JellyButton";
import { useAppStore } from "../stores/appStore";
import type { HistoryDay, HistoryDayInfo, SectorView, StockRow } from "../types";
import { api } from "../utils/api";
import { colorOf, fmtAmount, fmtPct } from "../utils/format";
import { eventLabel, eventTone } from "../utils/labels";

type PoolTab = "sealed" | "broken";

export function HistoryPage() {
  const notify = useAppStore((s) => s.notify);
  const [days, setDays] = useState<HistoryDayInfo[]>([]);
  const [day, setDay] = useState("");
  const [data, setData] = useState<HistoryDay | null>(null);
  const [idx, setIdx] = useState(0);
  const [sectors, setSectors] = useState<SectorView[]>([]);
  const [poolTab, setPoolTab] = useState<PoolTab>("sealed");
  const [pool, setPool] = useState<StockRow[]>([]);
  const [loading, setLoading] = useState(false);

  useEffect(() => {
    let alive = true;
    api
      .historyDays()
      .then((d) => {
        if (!alive) return;
        setDays(d);
        if (d.length > 0) setDay((cur) => cur || d[0].day);
      })
      .catch((e) => notify(`历史列表读取失败：${String(e)}`, "err"));
    return () => {
      alive = false;
    };
  }, [notify]);

  useEffect(() => {
    if (!day) return;
    let alive = true;
    setLoading(true);
    api
      .historyDay(day)
      .then((d) => {
        if (!alive) return;
        setData(d);
        setIdx(Math.max(0, d.marketSeries.length - 1));
      })
      .catch((e) => notify(`历史交易日读取失败：${String(e)}`, "err"))
      .finally(() => alive && setLoading(false));
    return () => {
      alive = false;
    };
  }, [day, notify]);

  const minute = data?.marketSeries[idx]?.minute ?? "";

  useEffect(() => {
    if (!day || !minute) return;
    let alive = true;
    Promise.all([api.historySectors(day, minute), api.historyPool(day, minute, poolTab)])
      .then(([s, p]) => {
        if (!alive) return;
        setSectors(s);
        setPool(p);
      })
      .catch(() => undefined);
    return () => {
      alive = false;
    };
  }, [day, minute, poolTab]);

  const exportSectors = async () => {
    const lines = ["代码,名称,涨幅%,热度,排名"];
    sectors.slice(0, 50).forEach((s) => lines.push(`${s.code},${s.name},${s.pct},${s.heat},${s.heatRank}`));
    try {
      const path = await api.exportCsv(`历史板块_${day}_${minute}.csv`, "\uFEFF" + lines.join("\n"));
      notify(`已导出：${path}`, "ok");
    } catch (e) {
      notify(`导出失败：${String(e)}`, "err");
    }
  };

  return (
    <div className="page">
      <div className="history-layout">
        <div style={{ display: "flex", flexDirection: "column", gap: 10, minHeight: 0 }}>
          <GlassCard title="历史交易日" subtitle={`保留最近 ${days.length} 个交易日`} className="full-card">
            <div className="date-list">
              {days.length === 0 && <div className="empty-state" style={{ minHeight: 100 }}>暂无历史数据<br />首次运行后按分钟采样入库</div>}
              {days.map((d) => (
                <button key={d.day} className={`date-item ${day === d.day ? "on" : ""}`} onClick={() => setDay(d.day)}>
                  <span>{d.day}</span>
                  <em>{d.rows} 行</em>
                </button>
              ))}
            </div>
          </GlassCard>

          <GlassCard title="当日事件" subtitle={`${data?.events.length ?? 0} 条`} className="full-card">
            <div className="event-feed">
              {(data?.events ?? []).slice(0, 40).map((e) => (
                <div className="event-item" key={e.id}>
                  <span className={`event-dot ${eventTone(e.kind)}`} />
                  <div className="event-main">
                    <div className="event-text">{e.text}</div>
                    <div className="event-meta">{e.minute} · {eventLabel(e.kind)}</div>
                  </div>
                </div>
              ))}
              {(!data || data.events.length === 0) && <div className="empty-state" style={{ minHeight: 80 }}>当日无事件记录</div>}
            </div>
          </GlassCard>
        </div>

        <div className="history-main">
          <GlassCard
            className="history-chart-card"
            title={`市场宽度回放 · ${day || "—"}`}
            subtitle={loading ? "加载中…" : minute ? `当前分钟 ${minute} · ${data?.limitUpCount ?? 0} 家涨停` : "选择交易日"}
          >
            <div className="slider-row">
              <span className="tiny dim">09:30</span>
              <input
                type="range"
                min={0}
                max={Math.max(0, (data?.marketSeries.length ?? 1) - 1)}
                value={idx}
                onChange={(e) => setIdx(Number(e.target.value))}
              />
              <span className="tiny dim">15:00</span>
              <span className="slider-value">{minute || "--:--"}</span>
            </div>
            {data && data.marketSeries.length > 0 ? (
              <EChart option={breadthOption(data.marketSeries)} height="100%" />
            ) : (
              <div className="empty-state" style={{ flex: 1 }}>
                <span className="glyph">▤</span>
                该交易日暂无分钟序列
              </div>
            )}
          </GlassCard>

          <div className="history-tables">
            <GlassCard
              title={`板块快照 ${minute}`}
              actions={<button className="jelly sm" onClick={exportSectors}>导出</button>}
              bodyClass="no-pad"
            >
              <DataTable<SectorView>
                rows={sectors.slice(0, 40)}
                rowKey={(r) => r.code}
                dense
                maxHeight="100%"
                columns={[
                  { key: "rank", title: "#", width: "32px", render: (r) => <RankMark rank={r.heatRank} /> },
                  { key: "name", title: "板块", render: (r) => <b style={{ fontWeight: 550 }}>{r.name}</b> },
                  { key: "pct", title: "涨幅", width: "70px", align: "right", render: (r) => <span className={`num ${colorOf(r.pct)}`}>{fmtPct(r.pct)}</span> },
                  { key: "heat", title: "热度", width: "58px", align: "right", render: (r) => <span className="num accent">{r.heat.toFixed(1)}</span> },
                  { key: "amt", title: "成交额", width: "78px", align: "right", render: (r) => <span className="num muted">{fmtAmount(r.amount)}</span> },
                ]}
              />
            </GlassCard>

            <GlassCard
              title="涨停 / 炸板池"
              actions={
                <Segmented
                  size="sm"
                  value={poolTab}
                  onChange={setPoolTab}
                  options={[
                    { value: "sealed", label: "封板" },
                    { value: "broken", label: "炸板" },
                  ]}
                />
              }
              bodyClass="no-pad"
            >
              <DataTable<StockRow>
                rows={pool}
                rowKey={(r) => r.code}
                dense
                maxHeight="100%"
                columns={[
                  { key: "name", title: "名称", render: (r) => <b style={{ fontWeight: 550 }}>{r.name}</b> },
                  { key: "pct", title: "涨幅", width: "66px", align: "right", render: (r) => <span className={`num ${colorOf(r.pct)}`}>{fmtPct(r.pct)}</span> },
                  { key: "time", title: "首封", width: "64px", align: "center", render: (r) => <span className="mono tiny">{r.firstTime || "—"}</span> },
                  { key: "lbc", title: "连板", width: "54px", align: "center", render: (r) => <Pill>{r.consecutive > 1 ? `${r.consecutive}板` : "首"}</Pill> },
                ]}
              />
            </GlassCard>
          </div>
        </div>
      </div>
    </div>
  );
}
