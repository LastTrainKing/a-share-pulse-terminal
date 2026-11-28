// 搜索框（带建议下拉）

import { useEffect, useMemo, useRef, useState } from "react";

export function SearchBox(props: {
  value: string;
  onChange: (v: string) => void;
  placeholder?: string;
  suggestions?: { code: string; name: string }[];
  onPick?: (code: string) => void;
  width?: string;
}) {
  const { value, onChange, placeholder, suggestions, onPick, width } = props;
  const [open, setOpen] = useState(false);
  const wrap = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const onDoc = (e: MouseEvent) => {
      if (wrap.current && !wrap.current.contains(e.target as Node)) setOpen(false);
    };
    document.addEventListener("mousedown", onDoc);
    return () => document.removeEventListener("mousedown", onDoc);
  }, []);

  const list = useMemo(() => (suggestions ?? []).slice(0, 8), [suggestions]);

  return (
    <div className="search-box" style={{ width }} ref={wrap}>
      <span className="search-icon">⌕</span>
      <input
        value={value}
        placeholder={placeholder ?? "搜索板块 / 拼音 / 首字母"}
        onChange={(e) => {
          onChange(e.target.value);
          setOpen(true);
        }}
        onFocus={() => setOpen(true)}
      />
      {value && (
        <button className="search-clear" onClick={() => onChange("")} title="清空">
          ×
        </button>
      )}
      {open && value && list.length > 0 && (
        <div className="search-pop">
          {list.map((s) => (
            <button
              key={s.code}
              className="search-item"
              onMouseDown={(e) => e.preventDefault()}
              onClick={() => {
                onPick?.(s.code);
                setOpen(false);
              }}
            >
              <span className="sname">{s.name}</span>
              <span className="scode">{s.code}</span>
            </button>
          ))}
        </div>
      )}
    </div>
  );
}
