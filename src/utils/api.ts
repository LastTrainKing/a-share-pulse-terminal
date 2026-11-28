// Tauri 命令封装：所有 IPC 调用集中于此，页面不得直接 invoke。

import { invoke } from "@tauri-apps/api/core";
import type {
  AppConfig,
  BigGain,
  Bootstrap,
  Cockpit,
  HistoryDay,
  HistoryDayInfo,
  MarketMinute,
  MinutePoint,
  SectorDetail,
  SectorView,
  StockRow,
  Surge,
  Topics,
  WatchItem,
} from "../types";

export const api = {
  bootstrap: () => invoke<Bootstrap>("get_bootstrap"),
  cockpit: () => invoke<Cockpit>("get_cockpit"),
  sectors: (kind: string) => invoke<SectorView[]>("get_sectors", { kind }),
  sectorDetail: (code: string) => invoke<SectorDetail>("get_sector_detail", { code }),
  manualRefresh: () => invoke<void>("manual_refresh"),
  health: () => invoke<Bootstrap["health"]>("get_health"),

  topics: () => invoke<Topics>("get_topics"),
  bigGain: () => invoke<BigGain>("get_big_gain"),
  surge: () => invoke<Surge>("get_surge"),

  listWatch: () => invoke<WatchItem[]>("list_watchlist"),
  addWatch: (code: string, name: string, kind: string) =>
    invoke<void>("add_watch", { code, name, kind }),
  removeWatch: (code: string) => invoke<void>("remove_watch", { code }),
  reorderWatch: (codes: string[]) => invoke<void>("reorder_watch", { codes }),

  saveLayout: (json: string) => invoke<void>("save_layout", { json }),
  loadLayout: () => invoke<string | null>("load_layout"),

  exportCsv: (filename: string, content: string) =>
    invoke<string>("export_csv", { filename, content }),
  openDataDir: () => invoke<void>("open_data_dir"),
  openPath: (path: string) => invoke<void>("open_path", { path }),
  backupDb: () => invoke<string>("backup_db"),
  restoreDb: (path: string) => invoke<string>("restore_db", { path }),
  readLogs: (limit: number) => invoke<string>("read_logs", { limit }),

  historyDays: () => invoke<HistoryDayInfo[]>("history_days"),
  historyDay: (day: string) => invoke<HistoryDay>("history_day", { day }),
  historySectors: (day: string, minute: string) =>
    invoke<SectorView[]>("history_sectors", { day, minute }),
  historyPool: (day: string, minute: string, pool: string) =>
    invoke<StockRow[]>("history_pool", { day, minute, pool }),
  historyMinutes: (day: string) => invoke<MarketMinute[]>("history_minutes", { day }),
  historySectorSeries: (day: string, code: string) =>
    invoke<MinutePoint[]>("history_sector_series", { day, code }),

  getSettings: () => invoke<AppConfig>("get_settings"),
  saveSettings: (settings: AppConfig) => invoke<AppConfig>("save_settings", { settings }),
  resetSettings: () => invoke<AppConfig>("reset_settings"),
  setAutostart: (enabled: boolean) => invoke<string>("set_autostart", { enabled }),
  dataDir: () => invoke<string>("get_data_dir"),
};
