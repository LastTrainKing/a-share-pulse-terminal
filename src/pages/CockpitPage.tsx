// 驾驶舱：情绪总览 + 六大榜单 + 资金地图 + 事件流 + 轮动时间轴

import { useState } from "react";
import { EChart } from "../charts/EChart";
import { bumpOption, treemapOption } from "../charts/options";
import { DataTable, Delta, Pill, RankMark } from "../components/DataTable";
import { GlassCard } from "../components/GlassCard";
import { Segmented } from "../components/JellyButton";
import { useAppStore } from "../stores/appStore";
import type { RankRow, TopLists } from "../types";
import { colorOf, fmtAmount, fmtAge, fmtPct } from "../utils/format";
import { classTone, eventLabel, eventTone, kindLabel } from "../utils/labels";

type ListKey = keyof TopLists;
type MapMetric = "amount" | "heat" | "surge";

const TABS: { key: ListKey; label: string }[] = [
  { key: "industryHeat", label: "行业热度" },
  { key: "conceptHeat", label: "概念热度" },
  { key: "industryPct", label: "行业涨幅" },
  { key: "conceptPct", label: "概念涨幅" },
  { key: "amountSurge", label: "成交额异动" },
  { key: "surge5m", label: "5 分钟异动" },
];

export function CockpitPage() {
  const cockpit = useAppStore((s) => s.cockpit);
  const boot = useAppStore((s) => s.boot);
  const openSector = useAppStore((s) => s.setSelectedSector);
  const [tab, setTab] = useState<ListKey>("industryHeat");
  const [metric, setMetric] = useState<MapMetric>("amount");

  if (!cockpit) {
    return (
      <div className="cockpit">
        <div className="skeleton" style={{ gridArea: "mood" }} />
        <div className="skeleton" style={{ gridArea: "board" }} />
        <div className="skeleton" style={{ gridArea: "side" }} />
        <div className="skeleton" style={{ gridArea: "bottom" }} />
      </div>
    );
  }

  const m = cockpit.market;
  const session = cockpit.session;
  const rows = cockpit.lists[tab] ?? [];
  const mapRows = [...cockpit.lists.industryHeat, ...cockpit.lists.conceptHeat]
    .sort((a, b) => Number(b.amount) - Number(a.amount))
    .slice(0, 40);
  const upPct = m.up + m.down + m.flat > 0 ? (m.up / (m.up + m.down + m.flat)) * 100 : 0;
  const downPct = m.up + m.down + m.flat > 0 ? (m.down / (m.up + m.down + m.flat)) * 100 : 0;
  const flatPct = m.up + m.down + m.flat > 0 ? (m.flat / (m.up + m.down + m.flat)) * 100 : 0;
  const scanRatio = m.total > 0 ? (m.scanned / m.total) * 100 : 0;

  return (
    <div className="cockpit">
      <GlassCard
        className="mood"
        title="市场情绪"
        subtitle={`${session.tradingDay} · ${session.label}`}
        actions={<span className={`status-badge ${session.isTrading ? "live" : "closed"}`}><i />{session.isTrading ? "盘中" : "非交易"}</span>}
      >
        <div className="mood-grid">
          <div className="stat-tile hot">
            <span className="lbl">上涨家数</span>
            <span className="val num up">{m.up.toLocaleString("zh-CN")}</span>
            <span className="sub">占比 {upPct.toFixed(1)}%</span>
          </div>
          <div className="stat-tile cool">
            <span className="lbl">下跌家数</span>
            <span className="val num down">{m.down.toLocaleString("zh-CN")}</span>
            <span className="sub">占比 {downPct.toFixed(1)}%</span>
          </div>
          <div className="stat-tile hot">
            <span className="lbl">涨停</span>
            <span className="val num up">{m.limitUp}</span>
            <span className="sub">炸板 {m.broken} · 触板 {m.touched}</span>
          </div>
          <div className="stat-tile gold">
            <span className="lbl">涨 &gt; 5%</span>
            <span className="val num" style={{ color: "var(--gold)" }}>{m.high5}</span>
            <span className="sub">其中 &gt; 8% {m.high8}</span>
          </div>
          <div className="stat-tile cool">
            <span className="lbl">跌停</span>
            <span className="val num down">{m.limitDown}</span>
            <span className="sub">平盘 {m.flat}</span>
          </div>
          <div className="stat-tile violet">
            <span className="lbl">两市成交</span>
            <span className="val num" style={{ fontSize: 17, color: "#c4b5fd" }}>{fmtAmount(m.amount)}</span>
            <span className="sub">扫描 {m.scanned}/{m.total}</span>
          </div>
        </div>

        <div className="breadth">
          <div className="breadth-bar">
            <span className="up-part" style={{ width: `${upPct}%` }} />
            <span className="flat-part" style={{ width: `${flatPct}%` }} />
            <span className="down-part" style={{ width: `${downPct}%` }} />
          </div>
          <div className="breadth-meta">
            <span className="up">涨 {upPct.toFixed(1)}%</span>
            <span className="dim">平 {flatPct.toFixed(1)}%</span>
            <span className="down">跌 {downPct.toFixed(1)}%</span>
          </div>
          <div className="mini-track" style={{ marginTop: 4 }}>
            <i style={{ width: `${Math.min(100, scanRatio)}%` }} />
          </div>
          <div className="breadth-meta">
            <span>全市场扫描覆盖</span>
            <span>{scanRatio.toFixed(0)}% · {fmtAge(m.scanAgeMs)}前</span>
          </div>
        </div>

        <div className="session-card">
          <div className="session-row">
            <span>数据版本</span>
            <b>#{cockpit.version}</b>
          </div>
          <div className="session-row">
            <span>交易日历</span>
            <b>{session.calendarVerified ? "已校验" : "推断"}</b>
          </div>
          <div className="session-row">
            <span>最近更新</span>
            <b>{new Date(cockpit.updatedAt).toLocaleTimeString("zh-CN", { hour12: false })}</b>
          </div>
          {session.note && <div className="tiny dim" style={{ lineHeight: 1.5 }}>{session.note}</div>}
          {cockpit.degraded && (
            <div className="tiny" style={{ color: "var(--gold)", lineHeight: 1.5 }}>
              ⚠ 降级运行：{cockpit.degradedReason ?? "部分数据源不可用"}
            </div>
          )}
          {boot?.degraded && <div className="tiny dim">启动时部分模块降级，详见设置 · 数据源健康</div>}
        </div>
      </GlassCard>

      <GlassCard
        className="board"
        title="热门榜单"
        subtitle="热度 = 涨停 / 大涨 / 成交额 / 放量 / 上涨占比 / 领涨股 加权"
        actions={
          <div className="board-tabs">
            {TABS.map((t) => (
              <button key={t.key} className={`tab-chip ${tab === t.key ? "on" : ""}`} onClick={() => setTab(t.key)}>
                {t.label}
              </button>
            ))}
          </div>
        }
        bodyClass="no-pad"
      >
        <DataTable<RankRow>
          rows={rows}
          rowKey={(r) => r.code}
          onRowClick={(r) => openSector(r.code)}
          maxHeight="100%"
          columns={[
            { key: "rank", title: "#", width: "34px", render: (r) => <RankMark rank={r.rank} /> },
            {
              key: "name",
              title: "板块",
              width: "23%",
              render: (r) => (
                <span className="sector-name">
                  <span className={`kind-dot ${r.kind === "industry" ? "i" : r.kind === "concept" ? "c" : "r"}`} />
                  <b>{r.name}</b>
                </span>
              ),
            },
            {
              key: "pct",
              title: "涨幅",
              width: "76px",
              align: "right",
              render: (r) => <span className={`num ${colorOf(r.pct)}`}>{fmtPct(r.pct)}</span>,
            },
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
            {
              key: "amount",
              title: "成交额",
              width: "82px",
              align: "right",
              render: (r) => <span className="num muted">{fmtAmount(r.amount)}</span>,
            },
            {
              key: "lead",
              title: "领涨",
              width: "19%",
              render: (r) => (
                <span className="lead-stock">
                  {r.leadName || "—"}
                  {r.leadName && <em>涨停 {r.limitUp} · 大涨 {r.bigGain}</em>}
                </span>
              ),
            },
            { key: "delta", title: "Δ5m", width: "52px", align: "right", render: (r) => <Delta value={r.delta} /> },
          ]}
        />
      </GlassCard>

      <div className="side">
        <GlassCard
          className="side-map"
          title="资金活跃度地图"
          subtitle="面积 = 成交额，颜色 = 涨跌幅"
          actions={<Segmented size="sm" value={metric} options={[{ value: "amount", label: "成交额" }, { value: "heat", label: "热度" }, { value: "surge", label: "异动" }]} onChange={setMetric} />}
          bodyClass="no-pad"
        >
          <EChart
            option={treemapOption(mapRows, metric)}
            height="100%"
            onClick={(p) => {
              const name = (p.name ?? "").split("\n")[0];
              const hit = mapRows.find((r) => r.name === name);
              if (hit) openSector(hit.code);
            }}
          />
        </GlassCard>

        <GlassCard
          className="side-events"
          title="异动时间线"
          subtitle={`近 ${cockpit.events.length} 条 · 封板 / 炸板 / 排名 / 放量`}
        >
          <div className="event-feed">
            {cockpit.events.length === 0 && (
              <div className="empty-state">
                <span className="glyph">◎</span>
                暂无事件。盘中每分钟扫描排名、封板与成交额突变。
              </div>
            )}
            {cockpit.events.slice(0, 40).map((e) => (
              <div className="event-item" key={e.id}>
                <span className={`event-dot ${eventTone(e.kind)}`} />
                <div className="event-main">
                  <div className="event-text">{e.text}</div>
                  <div className="event-meta">
                    <span>{e.minute}</span>
                    <span style={{ marginLeft: 6, opacity: 0.7 }}>{eventLabel(e.kind)}</span>
                  </div>
                </div>
              </div>
            ))}
          </div>
        </GlassCard>
      </div>

      <GlassCard
        className="bottom"
        title="热点轮动 · 排名时间轴"
        subtitle="行业热度 TOP10 的排名变化，越靠上越热"
        actions={<span className="tiny dim">最近 {cockpit.bump.length} 个采样点</span>}
        bodyClass="no-pad"
      >
        <div className="bottom-panes">
          {cockpit.bump.length > 1 ? (
            <EChart option={bumpOption(cockpit.bump)} height="100%" />
          ) : (
            <div className="empty-state">
              <span className="glyph">↗</span>
              分钟采样后生成排名时间轴（交易时段每分钟一个点）
            </div>
          )}
          <div className="persist-list">
            {cockpit.persistence.slice(0, 14).map((p) => (
              <div className="persist-item" key={p.code} onClick={() => openSector(p.code)}>
                <span className={`class-tag ${classTone(p.persistenceClass)}`}>{p.persistenceClass}</span>
                <span className="nm">{p.name}</span>
                <span className="num tiny dim">{p.persistence.toFixed(0)}</span>
                <Pill tone={p.pct >= 0 ? "up" : "down"}>{fmtPct(p.pct, 1)}</Pill>
              </div>
            ))}
            {cockpit.persistence.length === 0 && (
              <div className="empty-state" style={{ minHeight: 80 }}>
                持续性榜单按 5 分钟窗口排名稳定性计算
              </div>
            )}
          </div>
        </div>
      </GlassCard>
    </div>
  );
}
