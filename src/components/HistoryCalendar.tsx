import { useMemo, useState } from "react";
import { ChevronLeft, ChevronRight } from "lucide-react";
import { uiLocale } from "../i18n";

/** Local-date key `YYYY-MM-DD` of a timestamp. */
export function dayKey(ms: number): string {
  const d = new Date(ms);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
}

/** Month calendar that marks the days with changes and selects one of them. */
export function HistoryCalendar({
  timestamps,
  selected,
  onSelect,
}: {
  timestamps: number[];
  selected: string | null;
  onSelect: (day: string | null) => void;
}) {
  const counts = useMemo(() => {
    const m = new Map<string, number>();
    for (const t of timestamps) {
      const k = dayKey(t);
      m.set(k, (m.get(k) ?? 0) + 1);
    }
    return m;
  }, [timestamps]);

  const [month, setMonth] = useState(() => {
    const base = selected ? new Date(`${selected}T12:00:00`) : timestamps.length ? new Date(Math.max(...timestamps)) : new Date();
    return new Date(base.getFullYear(), base.getMonth(), 1);
  });

  const locale = uiLocale();
  const title = month.toLocaleDateString(locale, { month: "long", year: "numeric" });
  const weekdays = Array.from({ length: 7 }, (_, i) =>
    new Date(2024, 0, 7 + i).toLocaleDateString(locale, { weekday: "narrow" }),
  );
  const first = month.getDay();
  const days = new Date(month.getFullYear(), month.getMonth() + 1, 0).getDate();
  const cells: (number | null)[] = [...Array<null>(first).fill(null), ...Array.from({ length: days }, (_, i) => i + 1)];
  const max = Math.max(1, ...counts.values());
  const todayKey = dayKey(Date.now());

  const monthTotal = [...counts.entries()]
    .filter(([k]) => k.startsWith(`${month.getFullYear()}-${String(month.getMonth() + 1).padStart(2, "0")}`))
    .reduce((a, [, n]) => a + n, 0);

  const shift = (n: number) => setMonth(new Date(month.getFullYear(), month.getMonth() + n, 1));

  return (
    <div className="w-64 shrink-0 rounded-xl border border-zinc-800 bg-zinc-900/55 p-3 text-xs">
      <div className="mb-2 flex items-center justify-between">
        <button onClick={() => shift(-1)} className="rounded p-1 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-100">
          <ChevronLeft className="h-4 w-4" />
        </button>
        <div className="text-center">
          <div className="font-semibold capitalize text-zinc-100">{title}</div>
          <div className="text-[10px] text-zinc-500">{monthTotal} alteração(ões) no mês</div>
        </div>
        <button onClick={() => shift(1)} className="rounded p-1 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-100">
          <ChevronRight className="h-4 w-4" />
        </button>
      </div>
      <div className="grid grid-cols-7 gap-1 text-center">
        {weekdays.map((w, i) => (
          <div key={i} className="py-0.5 text-[10px] font-semibold uppercase text-zinc-500">
            {w}
          </div>
        ))}
        {cells.map((d, i) => {
          if (d === null) return <div key={`e${i}`} />;
          const k = `${month.getFullYear()}-${String(month.getMonth() + 1).padStart(2, "0")}-${String(d).padStart(2, "0")}`;
          const n = counts.get(k) ?? 0;
          const isSel = selected === k;
          const strength = n ? 0.2 + 0.6 * (n / max) : 0;
          return (
            <button
              key={k}
              disabled={n === 0}
              onClick={() => onSelect(isSel ? null : k)}
              title={n ? `${n} alteração(ões)` : undefined}
              style={n && !isSel ? { backgroundColor: `rgba(245, 158, 11, ${strength})` } : undefined}
              className={`relative flex h-8 flex-col items-center justify-center rounded-md leading-none ${
                isSel
                  ? "bg-amber-500 font-bold text-zinc-950"
                  : n
                    ? "font-semibold text-zinc-50 hover:ring-1 hover:ring-amber-400"
                    : "text-zinc-600"
              } ${k === todayKey && !isSel ? "ring-1 ring-zinc-500" : ""}`}
            >
              {d}
              {n > 0 && <span className={`mt-0.5 text-[8px] ${isSel ? "text-zinc-900" : "text-amber-100"}`}>{n}</span>}
            </button>
          );
        })}
      </div>
      {selected && (
        <button
          onClick={() => onSelect(null)}
          className="mt-2 w-full rounded-md border border-zinc-700 py-1 text-[11px] text-zinc-300 hover:bg-zinc-800"
        >
          Mostrar todos os dias
        </button>
      )}
    </div>
  );
}
