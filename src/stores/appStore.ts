// 全局状态（Zustand）：启动信息、驾驶舱快照、设置、页面与通知。

import { create } from "zustand";
import type { AppConfig, Bootstrap, Cockpit, PageKey } from "../types";
import { api } from "../utils/api";

export type ToastKind = "ok" | "warn" | "err";

export interface ToastItem {
  id: number;
  msg: string;
  kind: ToastKind;
}

interface AppStore {
  boot: Bootstrap | null;
  cockpit: Cockpit | null;
  settings: AppConfig | null;
  page: PageKey;
  toast: ToastItem | null;
  paused: boolean;
  loading: boolean;
  initializing: boolean;
  selectedSector: string | null;
  lastError: string | null;
  watchVersion: number;
  init: () => Promise<void>;
  refreshBoot: () => Promise<void>;
  refreshCockpit: () => Promise<void>;
  setPage: (p: PageKey) => void;
  notify: (msg: string, kind?: ToastKind) => void;
  setSelectedSector: (code: string | null) => void;
  setPaused: (v: boolean) => void;
  updateSettings: (s: AppConfig) => void;
  bumpWatch: () => void;
}

let toastSeq = 1;
let toastTimer: number | undefined;

export const useAppStore = create<AppStore>((set, get) => ({
  boot: null,
  cockpit: null,
  settings: null,
  page: "cockpit",
  toast: null,
  paused: false,
  loading: false,
  initializing: true,
  selectedSector: null,
  lastError: null,
  watchVersion: 0,

  init: async () => {
    try {
      const boot = await api.bootstrap();
      set({ boot, settings: boot.settings, initializing: false, lastError: null });
      applyTheme(boot.settings.ui.theme);
      await get().refreshCockpit();
    } catch (e) {
      set({ initializing: false, lastError: String(e) });
      get().notify(`启动数据加载失败：${String(e)}`, "err");
    }
  },

  refreshBoot: async () => {
    try {
      const boot = await api.bootstrap();
      set({ boot, settings: boot.settings });
    } catch (e) {
      set({ lastError: String(e) });
    }
  },

  refreshCockpit: async () => {
    try {
      const cockpit = await api.cockpit();
      set({ cockpit, loading: false, lastError: null });
    } catch (e) {
      set({ lastError: String(e) });
    }
  },

  setPage: (page) => set({ page }),

  notify: (msg, kind = "ok") => {
    const item = { id: toastSeq++, msg, kind };
    set({ toast: item });
    if (toastTimer) window.clearTimeout(toastTimer);
    toastTimer = window.setTimeout(() => {
      const cur = get().toast;
      if (cur && cur.id === item.id) set({ toast: null });
    }, 4200);
  },

  setSelectedSector: (selectedSector) => set({ selectedSector }),
  setPaused: (paused) => set({ paused }),
  updateSettings: (settings) => {
    set({ settings });
    applyTheme(settings.ui.theme);
  },
  bumpWatch: () => set({ watchVersion: get().watchVersion + 1 }),
}));

function applyTheme(theme: string) {
  const root = document.documentElement;
  root.classList.toggle("theme-light", theme === "light");
  root.dataset.theme = theme;
}
