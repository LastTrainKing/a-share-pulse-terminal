// 板块详情抽屉：指标、分钟曲线、成分股、自选与导出

import { useEffect, useState } from "react";
import { EChart } from "../charts/EChart";
import { sectorLineOption } from "../charts/options";
import { DataTable, Pill, StatusBadge } from "../components/DataTable";
import { JellyButton } from "../components/JellyButton";
import { Drawer } from "../components/Overlay";
import { useAppStore } from "../stores/appStore";
import type { SectorDetail, StockRow } from "../types";
import { api } from "../utils/api";
import { toCsv } from "../utils/csv";
import { colorOf, fmtAmount, fmtPct } from "../utils/format";
import { kindLabel, statusTone } from "../utils/labels";

export function SectorDrawer() {
  const code = useAppStore((s) => s.selectedSector);
  const close = () => useAppStore.getState().setSelectedSector(null);
  const notify = useAppStore((s) => s.notify);
  const bumpWatch = useAppStore((s) => s.bumpWatch);
  const version = useAppStore((s) => s.cockpit?.version ?? 0);
  const [detail, setDetail] = useState<SectorDetail | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    if (!code) {
      setDetail(null);
      return;
    }
    let alive = true;
    api
      .sectorDetail(code)
      .then((d) => alive && setDetail(d))
      .catch((e) => {
        if (alive) notify(`板块详情读取失败：${String(e)}`, "err");
      });
    return () => {
      alive = false;
    };
  }, [code, version, notify]);

  if (!code) return null;
  const s = detail?.sector;
  const stats = detail?.stats;

  const addWatch = async () => {
    if (!s) return;
    setBusy(true);
    try {
      await api.addWatch(s.code, s.name, s.kind);
      bumpWatch();
      notify(`已加入自选：${s.name}`, "ok");
    } catch (e) {
      notify(`加入自选失败：${String(e)}`, "err");
    } finally {
      setBusy(false);
    }
  };

  const exportMembers = async () => {
    if (!detail) return;
    const csv = toCsv(
      ["代码", "名称", "价格", "涨跌幅", "成交额", "状态"],
      detail.members.map((m) => [m.code, m.name, m.price, m.pct, m.amount, m.status])
    );
    try {
      const path = await api.exportCsv(`板块_${detail.sector.name}_成分股.csv`, csv);
      notify(`已导出：${path}`, "ok");
    } catch (e) {
      notify(`导出失败：${String(e)}`, "err");
    }
  };

  return (
    <Drawer
      open
      width={520}
      title={
        <>
          {s?.name ?? code}
          {s && <Pill tone="accent">{kindLabel(s.kind)}</Pill>}
        </>
      }
      subtitle={s ? `${s.code} · 热度第 ${s.heatRank} · 覆盖 ${s.coverage}` : "加载中…"}
      onClose={close}
    >
      {!detail || !s ? (
        <div className="empty-state">
          <span className="glyph">◌</span>
          正在读取板块详情…
        </div>
      ) : (
        <>
          <div className="detail-section">
            <div style={{ display: "flex", alignItems: "baseline", gap: 14, marginBottom: 10 }}>
              <span className={`num ${colorOf(s.pct)}`} style={{ fontSize: 34, fontWeight: 650 }}>
                {fmtPct(s.pct)}
              </span>
              <span className="num muted" style={{ fontSize: 12 }}>
                成交 {fmtAmount(s.amount)} · 上涨 {s.up} / 下跌 {s.down}
              </span>
              <div style={{ marginLeft: "auto", display: "flex", gap: 6 }}>
                <StatusBadge meta={s.meta} />
                <JellyButton size="sm" onClick={addWatch} disabled={busy}>
                  ★ 自选
                </JellyButton>
              </div>
            </div>
            <div className="detail-kpis">
              <div className="detail-kpi">
                <span>热度 H</span>
                <b className="accent">{s.heat.toFixed(1)}</b>
              </div>
              <div className="detail-kpi">
                <span>综合分 S</span>
                <b>{s.score.toFixed(1)}</b>
              </div>
              <div className="detail-kpi">
                <span>5 分钟异动 M</span>
                <b className={s.surge > 60 ? "up" : ""}>{s.surge.toFixed(1)}</b>
              </div>
              <div className="detail-kpi">
                <span>涨停 / 大涨</span>
                <b>
                  <span className="up">{stats?.limitUp ?? s.limitUp}</span>
                  <span className="dim"> / </span>
                  <span>{stats?.bigGain ?? s.bigGain}</span>
                </b>
              </div>
              <div className="detail-kpi">
                <span>Top3 集中度</span>
                <b>{stats ? `${(stats.top3AmountRatio * 100).toFixed(1)}%` : "--"}</b>
              </div>
              <div className="detail-kpi">
                <span>持续性</span>
                <b>{s.persistence.toFixed(0)}</b>
              </div>
            </div>
          </div>

          <div className="detail-section">
            <h4>
              分钟指标曲线
              <span className="dim tiny">{detail.series.length} 个采样点</span>
            </h4>
            {detail.series.length > 1 ? (
              <EChart option={sectorLineOption(detail.series)} height={200} />
            ) : (
              <div className="empty-state" style={{ minHeight: 120 }}>
                交易时段内每分钟采样一次，暂无足够数据
              </div>
            )}
          </div>

          <div className="detail-section">
            <h4>
              成分股 · {detail.memberTotal} 只
              <JellyButton size="sm" onClick={exportMembers}>
                导出 CSV
              </JellyButton>
            </h4>
            {detail.members.length === 0 ? (
              <div className="empty-state" style={{ minHeight: 90 }}>
                该板块成分股尚未抓取（概念板块按成交额轮转后台抓取）
              </div>
            ) : (
              <DataTable<StockRow>
                dense
                maxHeight="300px"
                rows={detail.members}
                rowKey={(r) => r.code}
                columns={[
                  {
                    key: "name",
                    title: "名称",
                    width: "84px",
                    render: (r) => <span className="sector-name"><b>{r.name}</b></span>,
                  },
                  { key: "code", title: "代码", width: "66px", render: (r) => <span className="mono dim tiny">{r.code}</span> },
                  { key: "price", title: "现价", width: "60px", align: "right", render: (r) => <span className="num">{r.price.toFixed(2)}</span> },
                  {
                    key: "pct",
                    title: "涨幅",
                    width: "66px",
                    align: "right",
                    render: (r) => <span className={`num ${colorOf(r.pct)}`}>{fmtPct(r.pct)}</span>,
                  },
                  { key: "amount", title: "成交额", width: "76px", align: "right", render: (r) => <span className="num muted">{fmtAmount(r.amount)}</span> },
                  {
                    key: "status",
                    title: "状态",
                    width: "76px",
                    align: "center",
                    render: (r) => <Pill tone={statusTone(r.status) as "up" | "down" | "warn" | "flat"}>{r.status}</Pill>,
                  },
                ]}
              />
            )}
          </div>

          <p className="tiny dim" style={{ lineHeight: 1.6 }}>
            数据来源：东方财富公开行情接口；指标由本地计算（热度 = 涨停×权重 + 大涨×权重 + 成交额×权重 +
            放量×权重 + 上涨占比×权重 + 领涨股×权重，按当日横截面百分位归一）。
          </p>
        </>
      )}
    </Drawer>
  );
}
