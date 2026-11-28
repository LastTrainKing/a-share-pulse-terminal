// 通知 Toast + 右侧抽屉

import type { ReactNode } from "react";
import { useAppStore } from "../stores/appStore";

export function Toast() {
  const toast = useAppStore((s) => s.toast);
  if (!toast) return null;
  return (
    <div className={`toast ${toast.kind}`} key={toast.id}>
      <span className="toast-dot" />
      {toast.msg}
    </div>
  );
}

export function Drawer(props: {
  open: boolean;
  title: ReactNode;
  subtitle?: ReactNode;
  onClose: () => void;
  children: ReactNode;
  width?: number;
}) {
  const { open, title, subtitle, onClose, children, width } = props;
  if (!open) return null;
  return (
    <div className="drawer-mask" onClick={onClose}>
      <aside className="drawer" style={{ width: width ?? 460 }} onClick={(e) => e.stopPropagation()}>
        <header className="drawer-head">
          <div>
            <h3>{title}</h3>
            {subtitle && <p>{subtitle}</p>}
          </div>
          <button className="drawer-close" onClick={onClose}>
            ×
          </button>
        </header>
        <div className="drawer-body">{children}</div>
      </aside>
    </div>
  );
}
