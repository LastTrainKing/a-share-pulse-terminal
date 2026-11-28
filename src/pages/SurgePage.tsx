// 5 分钟异动：M 公式排序、因子拆解、单板块曲线

import { useEffect, useMemo, useState } from "react";
import { EChart } from "../charts/EChart";
import { sectorLineOption } from "../charts/options";
import { DataTable, RankMark } from "../components/DataTable";
import { GlassCard } from "../components/GlassCard";
import { usePoll } from "../hooks/usePoll";
import { useAppStore } from "../stores/appStore";
import type { SectorDetail, SectorView, Surge } from "../types";
import { api } from "../utils/api";
import { colorOf, fmtAmount, fmtPct } from "../utils/format";

export function SurgePage() {
  const refreshMs = useAppStore((s) => s.settings?.ui.refreshMs ?? 1000);
  const paused = useAppStore((s) => s.paused);
  const notify = useAppStore((s) => s.notify);
  const [data, setData] = useState<Surge | null>(null);
  const [selected, setSelected] = useState<string>("");
  const [detail, setDetail] = useState<SectorDetail | null>(null);

  const load = async () => {
    try {
      const s = await api.surge();
      setData(s);
      setSelected((cur) => cur || s.rows[0]?.code || "");
    } catch (e) {
      notify(`异动数据读取失败：${String(e)}`, "err");
    }
  };
  usePoll(load, Math.max(2000, refreshMs * 2), !paused);

  useEffect(() => {
    if (!selected) return;
    let alive = true;
    api
      .sectorDetail(selected)
      .then((d) => alive && setDetail(d))
      .catch(() => undefined);
    return () => {
      alive = false;
    };
  }, [selected, data?.updatedAt]);

  const rows = data?.rows ?? [];
  const current: SectorView | undefined = useMemo(
    () => rows.find((r) => r.code === selected) ?? rows[0],
    [rows, selected]
  );
  const series = detail && detail.sector.code === selected ? detail.series : data?.series ?? [];
  const windowMinutes = data?.windowMinutes ?? 5;

  return (
    <div className="page">
      <div className="page-toolbar">
        <span className="toolbar-note">
          M = 0.35×放量 + 0.25×涨幅加速度 + 0.20×上涨家数变化 + 0.10×涨停增加 + 0.10×领涨股强度 · 窗口 {windowMinutes} 分钟
        </span>
        <span className="spacer" />
        <span className="toolbar-note">共 {rows.length} 个板块检出异动</span>
      </div>

      <div className="surge-layout">
        <GlassCard title="异动板块榜" subtitle="按 M 值排序，点击查看曲线" bodyClass="no-pad">
          <DataTable<SectorView>
            rows={rows}
            rowKey={(r) => r.code}
            onRowClick={(r) => setSelected(r.code)}
            maxHeight="100%"
            dense
            empty="非交易时段没有 5 分钟增量，M 记 0；盘中按滚动基准实时检测"
            columns={[
              { key: "rank", title: "#", width: "32px", render: (r) => <RankMark rank={r.surgeRank} /> },
              {
                key: "name",
                title: "板块",
                width: "22%",
                render: (r) => (
                  <span className="sector-name">
                    <span className={`kind-dot ${r.kind === "industry" ? "i" : r.kind === "concept" ? "c" : "r"}`} />
                    <b>{r.name}</b>
                  </span>
                ),
              },
              {
                key: "m",
                title: "M",
                width: "74px",
                align: "right",
                render: (r) => (
                  <span className="heat-cell">
                    <span className={`hv ${r.surge > 60 ? "up" : ""}`}>{r.surge.toFixed(1)}</span>
                    <span className="heat-bar"><i style={{ width: `${Math.min(100, r.surge)}%` }} /></span>
                  </span>
                ),
              },
              { key: "pct", title: "涨幅", width: "70px", align: "right", render: (r) => <span className={`num ${colorOf(r.pct)}`}>{fmtPct(r.pct)}</span> },
              { key: "amt", title: "Δ成交额", width: "84px", align: "right", render: (r) => <span className="num muted">{fmtAmount(r.amountDelta5m)}</span> },
              {
                key: "amtRatio",
                title: "放量比",
                width: "64px",
                align: "right",
                render: (r) => <span className={`num ${r.amountDeltaRatio > 0.3 ? "up" : "muted"}`}>{(r.amountDeltaRatio * 100).toFixed(0)}%</span>,
              },
              { key: "dr", title: "Δ排名", width: "58px", align: "right", render: (r) => <span className={`num ${r.delta5m < 0 ? "up" : "down"}`}>{r.delta5m}</span> },
              { key: "lu", title: "涨停", width: "48px", align: "center", render: (r) => <span className="num tiny up">{r.limitUp}</span> },
            ]}
          />
        </GlassCard>

        <GlassCard
          title={current ? `${current.name} · 分钟曲线` : "分钟曲线"}
          subtitle={current ? `M ${current.surge.toFixed(1)} · 热度 ${current.heat.toFixed(1)} · 排名 #${current.heatRank}` : "等待数据"}
        >
          {current && (
            <div className="surge-explain">
              <div className="surge-factor"><span>5分钟涨幅</span><b className={colorOf(current.pct)}>{fmtPct(current.pct)}</b></div>
              <div className="surge-factor"><span>Δ成交额</span><b>{fmtAmount(current.amountDelta5m)}</b></div>
              <div className="surge-factor"><span>放量比</span><b>{(current.amountDeltaRatio * 100).toFixed(0)}%</b></div>
              <div className="surge-factor"><span>排名变化</span><b>{current.delta5m}</b></div>
              <div className="surge-factor"><span>上涨/下跌</span><b><span className="up">{current.up}</span> / <span className="down">{current.down}</span></b></div>
            </div>
          )}
          {series.length > 1 ? (
            <EChart option={sectorLineOption(series)} height="100%" />
          ) : (
            <div className="empty-state" style={{ flex: 1 }}>
              <span className="glyph">∿</span>
              交易时段每分钟采样后生成曲线（M 依赖 5 分钟滚动基线）
            </div>
          )}
        </GlassCard>
      </div>
    </div>
  );
}
