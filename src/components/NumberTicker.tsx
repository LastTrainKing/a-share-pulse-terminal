// 数字滚动 / 果冻弹跳。逐字符渲染，变化的字符单独入场。

import { useEffect, useRef, useState } from "react";

export function NumberTicker(props: {
  value: number | null | undefined;
  format?: (v: number) => string;
  className?: string;
  colorize?: boolean;
  glow?: boolean;
}) {
  const { value, format, className, colorize, glow } = props;
  const text = value === null || value === undefined || Number.isNaN(value)
    ? "--"
    : format
      ? format(value)
      : Math.round(value).toLocaleString("zh-CN");
  const [bump, setBump] = useState(false);
  const prev = useRef(text);

  useEffect(() => {
    if (prev.current !== text) {
      prev.current = text;
      setBump(true);
      const t = window.setTimeout(() => setBump(false), 520);
      return () => window.clearTimeout(t);
    }
  }, [text]);

  const tone = colorize && value !== null && value !== undefined
    ? value > 0
      ? "up"
      : value < 0
        ? "down"
        : "flat"
    : "";

  return (
    <span className={`ticker ${tone} ${bump ? "bump" : ""} ${glow ? "glow" : ""} ${className ?? ""}`}>
      {text.split("").map((ch, i) => (
        <span className="ticker-char" key={`${i}-${ch}`}>
          {ch}
        </span>
      ))}
    </span>
  );
}
