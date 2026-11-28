// ECharts 封装：统一深色玻璃主题、尺寸自适应。

import * as echarts from "echarts";
import { useEffect, useRef } from "react";

export function EChart(props: {
  option: echarts.EChartsOption;
  height?: number | string;
  className?: string;
  onClick?: (params: { name?: string; data?: unknown }) => void;
}) {
  const { option, height, className, onClick } = props;
  const el = useRef<HTMLDivElement>(null);
  const chart = useRef<echarts.ECharts | null>(null);

  useEffect(() => {
    if (!el.current) return;
    const instance = echarts.init(el.current, undefined, { renderer: "canvas" });
    chart.current = instance;
    const ro = new ResizeObserver(() => instance.resize());
    ro.observe(el.current);
    return () => {
      ro.disconnect();
      instance.dispose();
      chart.current = null;
    };
  }, []);

  useEffect(() => {
    chart.current?.setOption(option, { notMerge: true, lazyUpdate: true });
  }, [option]);

  useEffect(() => {
    const inst = chart.current;
    if (!inst || !onClick) return;
    const handler = (p: unknown) => onClick(p as { name?: string; data?: unknown });
    inst.on("click", handler);
    return () => {
      inst.off("click", handler);
    };
  }, [onClick]);

  return <div ref={el} className={`echart ${className ?? ""}`} style={{ height: height ?? 260 }} />;
}
