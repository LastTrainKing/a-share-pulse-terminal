// 设置页：网络/权重/阈值/存储/外观/文案/自动化/运维

import { useState, type ReactNode } from "react";
import { GlassCard } from "../components/GlassCard";
import { JellyButton, Segmented } from "../components/JellyButton";
import { useAppStore } from "../stores/appStore";
import type { AppConfig, HealthItem } from "../types";
import { api } from "../utils/api";
import { fmtDateTime } from "../utils/format";

function Row(props: { label: string; hint?: string; children: ReactNode }) {
  return (
    <>
      <div className="form-row">
        <label>{props.label}</label>
        {props.children}
      </div>
      {props.hint && <div className="form-hint">{props.hint}</div>}
    </>
  );
}

function Num(props: {
  value: number;
  onChange: (v: number) => void;
  min?: number;
  max?: number;
  step?: number;
  suffix?: string;
}) {
  return (
    <input
      className="text-input mono"
      type="number"
      value={props.value}
      min={props.min}
      max={props.max}
      step={props.step ?? 1}
      onChange={(e) => props.onChange(Number(e.target.value))}
      style={{ textAlign: "right" }}
      aria-label={props.suffix}
    />
  );
}

function Sw(props: { on: boolean; onChange: (v: boolean) => void }) {
  return (
    <button className={`switch ${props.on ? "on" : ""}`} onClick={() => props.onChange(!props.on)} role="switch" aria-checked={props.on}>
      <span className="knob" />
    </button>
  );
}

function SliderRow(props: { label: string; value: number; onChange: (v: number) => void; digits?: number }) {
  return (
    <div className="weight-row">
      <span>{props.label}</span>
      <input
        type="range"
        min={0}
        max={1}
        step={0.01}
        value={props.value}
        onChange={(e) => props.onChange(Number(e.target.value))}
      />
      <b>{(props.value * 100).toFixed(0)}%</b>
    </div>
  );
}

function normalize(obj: Record<string, number>): Record<string, number> {
  const sum = Object.values(obj).reduce((a, b) => a + b, 0) || 1;
  return Object.fromEntries(Object.entries(obj).map(([k, v]) => [k, Math.round((v / sum) * 100) / 100]));
}

export function SettingsPage() {
  const settings = useAppStore((s) => s.settings);
  const boot = useAppStore((s) => s.boot);
  const updateSettings = useAppStore((s) => s.updateSettings);
  const notify = useAppStore((s) => s.notify);
  const [draft, setDraft] = useState<AppConfig | null>(settings);
  const [logs, setLogs] = useState("");
  const [restorePath, setRestorePath] = useState("");
  const [busy, setBusy] = useState(false);

  if (!settings || !draft) return <div className="empty-state">设置加载中…</div>;

  const update = (mut: (d: AppConfig) => void) => {
    setDraft((d) => {
      if (!d) return d;
      const next = structuredClone(d) as AppConfig;
      mut(next);
      return next;
    });
  };

  const save = async () => {
    setBusy(true);
    try {
      const saved = await api.saveSettings(draft);
      updateSettings(saved);
      setDraft(saved);
      notify("设置已保存，部分网络参数在下一轮采集生效", "ok");
    } catch (e) {
      notify(`保存失败：${String(e)}`, "err");
    } finally {
      setBusy(false);
    }
  };

  const reset = async () => {
    try {
      const cfg = await api.resetSettings();
      setDraft(cfg);
      updateSettings(cfg);
      notify("已恢复默认设置", "warn");
    } catch (e) {
      notify(`恢复默认失败：${String(e)}`, "err");
    }
  };

  const toggleAutostart = async (on: boolean) => {
    try {
      const msg = await api.setAutostart(on);
      update((d) => {
        d.automation.autostart = on;
      });
      notify(msg || (on ? "已开启开机自启" : "已关闭开机自启"), "ok");
    } catch (e) {
      notify(`开机自启设置失败：${String(e)}`, "err");
    }
  };

  const backup = async () => {
    try {
      const path = await api.backupDb();
      notify(`备份完成：${path}`, "ok");
    } catch (e) {
      notify(`备份失败：${String(e)}`, "err");
    }
  };

  const restore = async () => {
    if (!restorePath.trim()) return;
    try {
      const msg = await api.restoreDb(restorePath.trim());
      notify(msg, "ok");
    } catch (e) {
      notify(`恢复失败：${String(e)}`, "err");
    }
  };

  const loadLogs = async () => {
    try {
      setLogs(await api.readLogs(220));
    } catch (e) {
      notify(`日志读取失败：${String(e)}`, "err");
    }
  };

  const health: HealthItem[] = boot?.health ?? [];

  return (
    <div className="page">
      <div className="settings-scroll">
        <div className="settings-grid">
          <GlassCard title="刷新与网络" subtitle="协议间隔为下限，实际按分页轮转节流">
            <Row label="性能策略" hint="turbo 提高并发；eco 降低频率保护数据源">
              <Segmented
                size="sm"
                value={draft.network.strategy}
                onChange={(v) =>
                  update((d) => {
                    d.network.strategy = v;
                  })
                }
                options={[
                  { value: "turbo", label: "极速" },
                  { value: "standard", label: "标准" },
                  { value: "eco", label: "节能" },
                ]}
              />
            </Row>
            <Row label="界面刷新间隔 (ms)" hint="最低 6000ms；仅影响 UI 读取缓存，不影响全市场扫描">
              <Num
                value={draft.ui.refreshMs}
                min={6000}
                max={60000}
                step={1000}
                onChange={(v) =>
                  update((d) => {
                    d.ui.refreshMs = v;
                  })
                }
              />
            </Row>
            <Row label="板块列表间隔 (ms)" hint="最低 6000ms">
              <Num
                value={draft.network.sectorIntervalMs}
                min={6000}
                step={1000}
                onChange={(v) =>
                  update((d) => {
                    d.network.sectorIntervalMs = v;
                  })
                }
              />
            </Row>
            <Row label="涨停池间隔 (ms)" hint="最低 6000ms">
              <Num
                value={draft.network.poolIntervalMs}
                min={6000}
                step={1000}
                onChange={(v) =>
                  update((d) => {
                    d.network.poolIntervalMs = v;
                  })
                }
              />
            </Row>
            <Row label="指数间隔 (ms)" hint="最低 6000ms">
              <Num
                value={draft.network.indexIntervalMs}
                min={6000}
                step={1000}
                onChange={(v) =>
                  update((d) => {
                    d.network.indexIntervalMs = v;
                  })
                }
              />
            </Row>
            <Row label="全市场每 tick 页数" hint="60 页约 20 秒扫完；界面 6 秒刷新不等于全市场 6 秒重扫">
              <Num
                value={draft.network.sweepPagesPerTick}
                min={1}
                max={8}
                onChange={(v) =>
                  update((d) => {
                    d.network.sweepPagesPerTick = v;
                  })
                }
              />
            </Row>
            <Row label="最大并发">
              <Num
                value={draft.network.maxConcurrency}
                min={1}
                max={8}
                onChange={(v) =>
                  update((d) => {
                    d.network.maxConcurrency = v;
                  })
                }
              />
            </Row>
            <Row label="概念成分每批">
              <Num
                value={draft.network.conceptBatch}
                min={1}
                max={20}
                onChange={(v) =>
                  update((d) => {
                    d.network.conceptBatch = v;
                  })
                }
              />
            </Row>
            <Row label="概念轮转间隔 (ms)">
              <Num
                value={draft.network.conceptIntervalMs}
                min={5000}
                step={1000}
                onChange={(v) =>
                  update((d) => {
                    d.network.conceptIntervalMs = v;
                  })
                }
              />
            </Row>
            <Row label="闭市仍低频轮询">
              <Sw
                on={draft.network.pollWhenClosed}
                onChange={(v) =>
                  update((d) => {
                    d.network.pollWhenClosed = v;
                  })
                }
              />
            </Row>
          </GlassCard>

          <GlassCard
            title="指标权重"
            subtitle="横截面百分位归一后加权，修改后立即重算"
            actions={
              <JellyButton
                size="sm"
                onClick={() =>
                  update((d) => {
                    d.metrics.heat = normalize(d.metrics.heat as unknown as Record<string, number>) as unknown as typeof d.metrics.heat;
                    d.metrics.score = normalize(d.metrics.score as unknown as Record<string, number>) as unknown as typeof d.metrics.score;
                    d.metrics.surge = normalize(d.metrics.surge as unknown as Record<string, number>) as unknown as typeof d.metrics.surge;
                  })
                }
              >
                一键归一
              </JellyButton>
            }
          >
            <div className="tiny dim" style={{ marginBottom: 4 }}>热度 H 权重（默认 25/20/20/15/10/10）</div>
            <SliderRow label="涨停家数" value={draft.metrics.heat.limitUp} onChange={(v) => update((d) => { d.metrics.heat.limitUp = v; })} />
            <SliderRow label="大涨家数" value={draft.metrics.heat.bigGain} onChange={(v) => update((d) => { d.metrics.heat.bigGain = v; })} />
            <SliderRow label="成交额" value={draft.metrics.heat.amount} onChange={(v) => update((d) => { d.metrics.heat.amount = v; })} />
            <SliderRow label="成交额变化" value={draft.metrics.heat.amountChange} onChange={(v) => update((d) => { d.metrics.heat.amountChange = v; })} />
            <SliderRow label="上涨占比" value={draft.metrics.heat.upRatio} onChange={(v) => update((d) => { d.metrics.heat.upRatio = v; })} />
            <SliderRow label="领涨股强度" value={draft.metrics.heat.lead} onChange={(v) => update((d) => { d.metrics.heat.lead = v; })} />
            <div className="tiny dim" style={{ marginTop: 8, marginBottom: 4 }}>综合分 S 权重（P 0.6 / H 0.4）</div>
            <SliderRow label="涨幅分 P" value={draft.metrics.score.p} onChange={(v) => update((d) => { d.metrics.score.p = v; })} />
            <SliderRow label="热度分 H" value={draft.metrics.score.h} onChange={(v) => update((d) => { d.metrics.score.h = v; })} />
            <div className="tiny dim" style={{ marginTop: 8, marginBottom: 4 }}>异动 M 权重（35/25/20/10/10）</div>
            <SliderRow label="放量" value={draft.metrics.surge.amountDelta} onChange={(v) => update((d) => { d.metrics.surge.amountDelta = v; })} />
            <SliderRow label="涨幅加速度" value={draft.metrics.surge.pctDelta} onChange={(v) => update((d) => { d.metrics.surge.pctDelta = v; })} />
            <SliderRow label="上涨家数变化" value={draft.metrics.surge.upDelta} onChange={(v) => update((d) => { d.metrics.surge.upDelta = v; })} />
            <SliderRow label="涨停增加" value={draft.metrics.surge.limitDelta} onChange={(v) => update((d) => { d.metrics.surge.limitDelta = v; })} />
            <SliderRow label="领涨股" value={draft.metrics.surge.lead} onChange={(v) => update((d) => { d.metrics.surge.lead = v; })} />
            <div className="weight-sum">
              <span>权重合计</span>
              <b>{Object.values(draft.metrics.heat).reduce((a, b) => a + b, 0).toFixed(2)}</b>
            </div>
          </GlassCard>

          <GlassCard title="阈值与口径" subtitle="持续性分级与大涨阈值">
            <Row label="大涨阈值 (%)">
              <Num value={draft.metrics.bigGainThreshold} min={1} max={20} onChange={(v) => update((d) => { d.metrics.bigGainThreshold = v; })} />
            </Row>
            <Row label="强持续分数">
              <Num value={draft.metrics.persistence.strongScore} min={0} max={100} onChange={(v) => update((d) => { d.metrics.persistence.strongScore = v; })} />
            </Row>
            <Row label="强持续排名标准差 ≤">
              <Num value={draft.metrics.persistence.strongStd} min={0} max={50} onChange={(v) => update((d) => { d.metrics.persistence.strongStd = v; })} />
            </Row>
            <Row label="逐渐走强分数">
              <Num value={draft.metrics.persistence.risingScore} min={0} max={100} onChange={(v) => update((d) => { d.metrics.persistence.risingScore = v; })} />
            </Row>
            <Row label="脉冲分数上限">
              <Num value={draft.metrics.persistence.pulseScore} min={0} max={100} onChange={(v) => update((d) => { d.metrics.persistence.pulseScore = v; })} />
            </Row>
            <Row label="脉冲异动下限">
              <Num value={draft.metrics.persistence.pulseSurge} min={0} max={200} onChange={(v) => update((d) => { d.metrics.persistence.pulseSurge = v; })} />
            </Row>
            <Row label="走弱分数">
              <Num value={draft.metrics.persistence.fadeScore} min={0} max={100} onChange={(v) => update((d) => { d.metrics.persistence.fadeScore = v; })} />
            </Row>
          </GlassCard>

          <GlassCard title="存储与备份" subtitle="SQLite WAL · 原子备份 · 自动清理">
            <Row label="数据保留 (交易日)">
              <Num value={draft.storage.retentionDays} min={5} max={120} onChange={(v) => update((d) => { d.storage.retentionDays = v; })} />
            </Row>
            <Row label="清理时刻" hint="收盘后执行 prune + vacuum">
              <span style={{ display: "flex", gap: 6 }}>
                <Num value={draft.storage.cleanupHour} min={0} max={23} onChange={(v) => update((d) => { d.storage.cleanupHour = v; })} />
                <Num value={draft.storage.cleanupMinute} min={0} max={59} onChange={(v) => update((d) => { d.storage.cleanupMinute = v; })} />
              </span>
            </Row>
            <Row label="数据目录">
              <span className="tiny dim" style={{ wordBreak: "break-all", textAlign: "right" }}>{boot?.dataDir ?? "--"}</span>
            </Row>
            <div style={{ display: "flex", gap: 6, flexWrap: "wrap", paddingTop: 6 }}>
              <JellyButton size="sm" onClick={() => void api.openDataDir().catch(() => notify("打开目录失败", "err"))}>打开目录</JellyButton>
              <JellyButton size="sm" onClick={backup}>立即备份</JellyButton>
            </div>
            <div style={{ display: "flex", gap: 6, marginTop: 8 }}>
              <input className="text-input mono" placeholder="备份文件路径" value={restorePath} onChange={(e) => setRestorePath(e.target.value)} style={{ flex: 1 }} />
              <JellyButton size="sm" onClick={restore}>恢复</JellyButton>
            </div>
          </GlassCard>

          <GlassCard title="外观与交互" subtitle="深/浅主题均满足对比度">
            <Row label="主题">
              <Segmented
                size="sm"
                value={draft.ui.theme}
                onChange={(v) => update((d) => { d.ui.theme = v; })}
                options={[
                  { value: "dark", label: "深空" },
                  { value: "light", label: "晨雾" },
                ]}
              />
            </Row>
            <Row label="页面行数">
              <Num value={draft.ui.pageSize} min={20} max={200} step={10} onChange={(v) => update((d) => { d.ui.pageSize = v; })} />
            </Row>
            <Row label="显示资金树图">
              <Sw on={draft.ui.showTreemap} onChange={(v) => update((d) => { d.ui.showTreemap = v; })} />
            </Row>
            <Row label="显示轮动时间轴">
              <Sw on={draft.ui.showBump} onChange={(v) => update((d) => { d.ui.showBump = v; })} />
            </Row>
            <Row label="减弱动效" hint="尊重 prefers-reduced-motion；此处强制关闭">
              <Sw on={draft.ui.reduceMotion} onChange={(v) => update((d) => { d.ui.reduceMotion = v; })} />
            </Row>
          </GlassCard>

          <GlassCard title="自动化" subtitle="开机自启写入 HKCU Run；托盘常驻">
            <Row label="开机自启">
              <Sw on={draft.automation.autostart} onChange={(v) => void toggleAutostart(v)} />
            </Row>
            <Row label="关闭窗口最小化到托盘">
              <Sw on={draft.automation.tray} onChange={(v) => update((d) => { d.automation.tray = v; })} />
            </Row>
            <Row label="启动时最小化">
              <Sw on={draft.automation.startMinimized} onChange={(v) => update((d) => { d.automation.startMinimized = v; })} />
            </Row>
          </GlassCard>

          <GlassCard title="界面文案" subtitle="可自定义标题与导航名称">
            {(
              [
                ["appTitle", "应用标题"],
                ["tagline", "副标题"],
                ["cockpit", "驾驶舱"],
                ["sectors", "板块"],
                ["limitUp", "涨停"],
                ["bigGain", "大涨"],
                ["surge5m", "5分钟异动"],
                ["history", "历史回放"],
                ["settings", "设置"],
              ] as [keyof AppConfig["naming"], string][]
            ).map(([key, label]) => (
              <Row key={key} label={label}>
                <input
                  className="text-input"
                  value={draft.naming[key]}
                  onChange={(e) => update((d) => { d.naming[key] = e.target.value; })}
                />
              </Row>
            ))}
          </GlassCard>

          <GlassCard title="数据源" subtitle="东方财富公开行情；失败自动降级并标注">
            <Row label="push2 主机">
              <input className="text-input mono" value={draft.datasource.push2Host} onChange={(e) => update((d) => { d.datasource.push2Host = e.target.value; })} />
            </Row>
            <Row label="push2ex 主机">
              <input className="text-input mono" value={draft.datasource.push2exHost} onChange={(e) => update((d) => { d.datasource.push2exHost = e.target.value; })} />
            </Row>
            <Row label="push2his 主机">
              <input className="text-input mono" value={draft.datasource.push2hisHost} onChange={(e) => update((d) => { d.datasource.push2hisHost = e.target.value; })} />
            </Row>
            <Row label="允许备用域名">
              <Sw on={draft.datasource.enableFallback} onChange={(v) => update((d) => { d.datasource.enableFallback = v; })} />
            </Row>
          </GlassCard>

          <GlassCard title="数据源健康" subtitle="连续 5 次失败熔断 60 秒">
            {health.length === 0 && <div className="tiny dim">尚无采集统计</div>}
            {health.map((h) => (
              <div className="form-row" key={h.class}>
                <label style={{ display: "flex", alignItems: "center", gap: 6 }}>
                  <span className={`health-dot ${h.ok ? "" : "bad"}`} />
                  {h.label || h.class}
                </label>
                <span className="tiny dim" style={{ textAlign: "right" }}>
                  {h.circuitOpen ? "熔断" : h.ok ? "正常" : "异常"} · {h.lastLatencyMs}ms
                </span>
              </div>
            ))}
            {health.some((h) => h.lastError) && (
              <div className="form-hint">{health.find((h) => h.lastError)?.lastError}</div>
            )}
          </GlassCard>

          <GlassCard
            title="运行日志"
            subtitle="最近日志（tracing 写入本地 app.log）"
            actions={<JellyButton size="sm" onClick={loadLogs}>读取</JellyButton>}
          >
            {logs ? <div className="log-view">{logs}</div> : <div className="tiny dim">点击读取最近 220 行日志。</div>}
            <div className="tiny dim" style={{ marginTop: 8 }}>
              应用版本 {boot?.appVersion ?? "--"} · 启动于 {fmtDateTime(boot?.startedAt)}
            </div>
          </GlassCard>
        </div>

        <div className="settings-actions">
          <JellyButton onClick={reset}>恢复默认</JellyButton>
          <JellyButton variant="primary" onClick={save} disabled={busy}>
            {busy ? "保存中…" : "保存设置"}
          </JellyButton>
        </div>
      </div>
    </div>
  );
}
