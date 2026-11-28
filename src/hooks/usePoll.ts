// 定时轮询 hook：UI 刷新 ≠ 网络请求，后端缓存按协议间隔采集。

import { useEffect, useRef } from "react";

export function usePoll(fn: () => void | Promise<void>, ms: number, enabled = true) {
  const ref = useRef(fn);
  ref.current = fn;
  useEffect(() => {
    if (!enabled) return;
    let alive = true;
    const tick = () => {
      if (!alive) return;
      void ref.current();
    };
    tick();
    const id = window.setInterval(tick, Math.max(500, ms));
    return () => {
      alive = false;
      window.clearInterval(id);
    };
  }, [ms, enabled]);
}
