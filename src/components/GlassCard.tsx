// 液态玻璃卡片

import type { ReactNode } from "react";

export function GlassCard(props: {
  title?: ReactNode;
  subtitle?: ReactNode;
  actions?: ReactNode;
  children?: ReactNode;
  className?: string;
  bodyClass?: string;
  noPad?: boolean;
  tone?: "default" | "emphasis";
}) {
  const { title, subtitle, actions, children, className, bodyClass, noPad, tone } = props;
  return (
    <section className={`glass-card ${tone === "emphasis" ? "emphasis" : ""} ${className ?? ""}`}>
      {(title || actions) && (
        <header className="glass-head">
          <div className="glass-title-wrap">
            {title && <h3 className="glass-title">{title}</h3>}
            {subtitle && <div className="glass-sub">{subtitle}</div>}
          </div>
          {actions && <div className="glass-actions">{actions}</div>}
        </header>
      )}
      <div className={`glass-body ${noPad ? "no-pad" : ""} ${bodyClass ?? ""}`}>{children}</div>
    </section>
  );
}
