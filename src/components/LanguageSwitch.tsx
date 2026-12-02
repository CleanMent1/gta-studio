import { useEffect, useRef, useState } from "react";
import { Check, Languages } from "lucide-react";
import { getLang, LANGS, onLangChange, setLang, type Lang } from "../i18n";

/** Botão do cabeçalho que abre a lista de idiomas da interface (cada nome no próprio idioma). */
export default function LanguageSwitch() {
  const [lang, setLocal] = useState<Lang>(getLang());
  const [open, setOpen] = useState(false);
  const wrapRef = useRef<HTMLDivElement | null>(null);
  useEffect(() => onLangChange(setLocal), []);
  useEffect(() => {
    if (!open) return;
    const close = (e: MouseEvent) => {
      if (!wrapRef.current?.contains(e.target as Node)) setOpen(false);
    };
    window.addEventListener("mousedown", close);
    return () => window.removeEventListener("mousedown", close);
  }, [open]);
  const current = LANGS.find((l) => l.id === lang) ?? LANGS[0];
  return (
    <div ref={wrapRef} className="relative ml-1" data-no-i18n>
      <button
        type="button"
        onClick={() => setOpen((o) => !o)}
        title={LANGS.map((l) => l.name).join(" · ")}
        aria-label={LANGS.map((l) => l.name).join(" · ")}
        className="flex items-center gap-1 rounded px-1.5 py-1 text-[11px] font-semibold text-zinc-300 hover:bg-zinc-800"
      >
        <Languages className="h-3.5 w-3.5" />
        {current?.short}
      </button>
      {open && (
        <div className="absolute right-0 top-full z-50 mt-1 min-w-[150px] rounded-md border border-zinc-800 bg-zinc-950 p-1 shadow-xl">
          {LANGS.map((l) => (
            <button
              key={l.id}
              type="button"
              onClick={() => {
                setOpen(false);
                void setLang(l.id);
              }}
              className="flex w-full items-center gap-2 rounded px-2 py-1.5 text-left text-xs text-zinc-200 hover:bg-zinc-800"
            >
              <span className="w-6 font-semibold text-zinc-400">{l.short}</span>
              <span className="flex-1">{l.name}</span>
              {l.id === lang && <Check className="h-3.5 w-3.5 text-amber-400" />}
            </button>
          ))}
        </div>
      )}
    </div>
  );
}
