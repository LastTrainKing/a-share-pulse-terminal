// 果冻质感按钮 / 分段控件

import type { ButtonHTMLAttributes, ReactNode } from "react";

export function JellyButton(props: ButtonHTMLAttributes<HTMLButtonElement> & {
  variant?: "primary" | "ghost" | "danger";
  size?: "sm" | "md";
  icon?: ReactNode;
  active?: boolean;
}) {
  const { variant = "ghost", size = "md", icon, active, className, children, ...rest } = props;
  return (
    <button
      className={`jelly ${variant} ${size} ${active ? "active" : ""} ${className ?? ""}`}
      {...rest}
    >
      {icon && <span className="jelly-icon">{icon}</span>}
      {children}
    </button>
  );
}

export function Segmented<T extends string>(props: {
  value: T;
  options: { value: T; label: string }[];
  onChange: (v: T) => void;
  size?: "sm" | "md";
}) {
  return (
    <div className={`segmented ${props.size ?? "md"}`}>
      {props.options.map((o) => (
        <button
          key={o.value}
          className={`seg-item ${props.value === o.value ? "on" : ""}`}
          onClick={() => props.onChange(o.value)}
        >
          {o.label}
        </button>
      ))}
    </div>
  );
}
