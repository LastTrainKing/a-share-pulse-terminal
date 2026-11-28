// 应用外壳：侧栏导航、指数条、刷新控制、页面路由

import { listen } from "@tauri-apps/api/event";
import { useEffect, useRef } from "react";
import { SectorDrawer } from "./components/SectorDrawer";
import { Toast } from "./components/Overlay";
import { JellyButton, Segmented } from "./components/JellyButton";
import { usePoll } from "./hooks/usePoll";
import { BigGainPage } from "./pages/BigGainPage";
import { CockpitPage } from "./pages/CockpitPage";
import { HistoryPage } from "./pages/HistoryPage";
import { LimitUpPage } from "./pages/LimitUpPage";
import { SectorsPage } from "./pages/SectorsPage";
import { SettingsPage } from "./pages/SettingsPage";
import { SurgePage } from "./pages/SurgePage";
import { useAppStore } from "./stores/appStore";
import type { PageKey } from "./types";
import { api } from "./utils/api";
import { colorOf, fmtPct } from "./utils/format";

const NAV: { key: PageKey; icon: string; label: keyof import("./types").NamingConfig }[] = [
  { key: "cockpit", icon: "◎", label: "cockpit" },
  { key: "sectors", icon: "▦", label: "sectors" },
  { key: "limit_up", icon: "▲", label: "limitUp" },
  { key: "big_gain", icon: "✦", label: "bigGain" },
  { key: "surge_5m", icon: "∿", label: "surge5m" },
  { key: "history", icon: "◷", label: "history" },
  { key: "settings", icon: "⚙", label: "settings" },
];

const PRESETS = [
  { value: "6000", label: "6s" },
  { value: "10000", label: "10s" },
  { value: "30000", label: "30s" },
  { value: "60000", label: "60s" },
];

export function App() {
  const init = useAppStore((s) => s.init);
  const initDone = useRef(false);
  const page = useAppStore((s) => s.page);
  const setPage = useAppStore((s) => s.setPage);
  const boot = useAppStore((s) => s.boot);
  const cockpit = useAppStore((s) => s.cockpit);
  const settings = useAppStore((s) => s.settings);
  const paused = useAppStore((s) => s.paused);
  const setPaused = useAppStore((s) => s.setPaused);
  const refreshCockpit = useAppStore((s) => s.refreshCockpit);
  const updateSettings = useAppStore((s) => s.updateSettings);
  const notify = useAppStore((s) => s.notify);
  const lastError = useAppStore((s) => s.lastError);
  const initializing = useAppStore((s) => s.initializing);

  useEffect(() => {
    if (initDone.current) return;
    initDone.current = true;
    void init();
  }, [init]);

  const refreshMs = settings?.ui.refreshMs ?? 6000;
  usePoll(refreshCockpit, refreshMs, !paused);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let disposed = false;
    let last = 0;
    listen("market-tick", () => {
      const now = Date.now();
      // 事件推送不能绕过 6 秒下限；否则界面仍会被后台 tick 拉到秒级
      if (now - last < refreshMs) return;
      last = now;
      void refreshCockpit();
    })
      .then((fn) => {
        if (disposed) fn();
        else unlisten = fn;
      })
      .catch(() => undefined);
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, [refreshCockpit, refreshMs]);

  const changeRefresh = async (v: string) => {
    if (!settings) return;
    const next = { ...settings, ui: { ...settings.ui, refreshMs: Number(v) } };
    updateSettings(next);
    try {
      const saved = await api.saveSettings(next);
      updateSettings(saved);
    } catch (e) {
      notify(`刷新间隔保存失败：${String(e)}`, "err");
    }
  };

  const manual = async () => {
    try {
      await api.manualRefresh();
      notify("已触发全量刷新（板块 / 全市场 / 池 / 指数）", "ok");
      window.setTimeout(() => {
        void refreshCockpit();
        void useAppStore.getState().refreshBoot();
      }, 1500);
    } catch (e) {
      notify(`手动刷新失败：${String(e)}`, "err");
    }
  };

  const naming = boot?.naming ?? settings?.naming;
  const session = cockpit?.session ?? boot?.session;
  const health = cockpit?.health ?? boot?.health ?? [];
  const badHealth = health.filter((h) => !h.ok || h.circuitOpen);
  const preset = PRESETS.reduce((best, p) =>
    Math.abs(Number(p.value) - refreshMs) < Math.abs(Number(best.value) - refreshMs) ? p : best
  , PRESETS[0]);

  return (
    <div className="app-shell">
      <aside className="sidebar">
        <div className="brand">
          <div className="brand-mark">
            <svg viewBox="0 0 24 24" fill="none" aria-hidden>
              <path d="M2 15h4l3-8 4 12 4-7 3 4h4" stroke="rgba(255,255,255,0.95)" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" />
            </svg>
          </div>
          <div className="brand-text">
            <b>{naming?.appTitle ?? "A股热点脉冲"}</b>
            <span>PULSE TERMINAL</span>
          </div>
        </div>

        <nav className="nav">
          {NAV.map((n) => (
            <button key={n.key} className={`nav-item ${page === n.key ? "on" : ""}`} onClick={() => setPage(n.key)}>
              <span className="nav-icon">{n.icon}</span>
              <span className="nav-label">{naming?.[n.label] ?? n.key}</span>
            </button>
          ))}
        </nav>

        <div className="sidebar-foot">
          <div className="health-line">
            <span className={`health-dot ${badHealth.length > 0 ? "bad" : ""}`} />
            {badHealth.length > 0 ? `${badHealth.length} 个源异常` : "数据源正常"}
          </div>
          <div className="health-line" style={{ opacity: 0.65 }}>
            v{boot?.appVersion ?? "--"} · {session?.tradingDay ?? "--"}
          </div>
        </div>
      </aside>

      <main className="main">
        <div className="topbar">
          <div className="topbar-title">
            <h1>{pageTitle(page, naming)}</h1>
            <span>
              {session?.label ?? "等待数据"} · {session?.serverTime ?? "--"} · {paused ? "已暂停刷新" : `UI ${Math.round(refreshMs / 1000) || 1}s`}
            </span>
          </div>

          <div className="index-strip">
            {(cockpit?.indexes ?? []).map((idx) => (
              <div className="index-chip" key={idx.code}>
                <span className="nm">{idx.name}</span>
                <span className="pv">
                  <span className={colorOf(idx.pct)}>{idx.price.toFixed(2)}</span>
                  <small className={colorOf(idx.pct)}>{fmtPct(idx.pct)}</small>
                </span>
              </div>
            ))}
            {(cockpit?.indexes ?? []).length === 0 && <span className="tiny dim">指数加载中…</span>}
          </div>

          <div className="topbar-right">
            <Segmented value={preset.value} onChange={changeRefresh} options={PRESETS} size="sm" />
            <button className="icon-btn" title={paused ? "继续刷新" : "暂停 UI 刷新"} onClick={() => setPaused(!paused)}>
              {paused ? "▶" : "❚❚"}
            </button>
            <button className="icon-btn" title="手动全量刷新" onClick={manual}>⟳</button>
          </div>
        </div>

        {(lastError || (boot?.degraded && initializing === false)) && (
          <div className="page-toolbar" style={{ borderColor: "rgba(255,77,109,0.3)" }}>
            <span className="tiny" style={{ color: "var(--up)" }}>
              {lastError ? `数据异常：${lastError}` : "启动降级：部分模块不可用，已按可用数据展示"}
            </span>
            <span className="spacer" />
            <JellyButton size="sm" onClick={() => void refreshCockpit()}>重试</JellyButton>
          </div>
        )}

        <div className="page-host">
          {page === "cockpit" && <CockpitPage />}
          {page === "sectors" && <SectorsPage />}
          {page === "limit_up" && <LimitUpPage />}
          {page === "big_gain" && <BigGainPage />}
          {page === "surge_5m" && <SurgePage />}
          {page === "history" && <HistoryPage />}
          {page === "settings" && <SettingsPage />}
        </div>
      </main>

      <SectorDrawer />
      <Toast />
    </div>
  );
}

function pageTitle(page: PageKey, naming?: import("./types").NamingConfig): string {
  if (!naming) return page;
  const map: Record<PageKey, string> = {
    cockpit: naming.cockpit,
    sectors: naming.sectors,
    limit_up: naming.limitUp,
    big_gain: naming.bigGain,
    surge_5m: naming.surge5m,
    history: naming.history,
    settings: naming.settings,
  };
  return map[page];
}
