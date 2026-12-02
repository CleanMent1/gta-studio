import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { getVersion } from "@tauri-apps/api/app";
import { Download, Loader2, Sparkles, X } from "lucide-react";

const LATEST_RELEASE_API = "https://api.github.com/repos/CleanMent1/gta-studio/releases/latest";
const SKIP_KEY = "gta_studio_update_skip";

interface ReleaseInfo {
  tag: string;
  pageUrl: string;
  notes: string;
  setupUrl: string | null;
}

/** "v1.2.3" → [1, 2, 3]; versions with other text are ignored. */
function parseVersion(v: string): number[] | null {
  const m = /^v?(\d+)\.(\d+)\.(\d+)$/.exec(v.trim());
  return m ? [Number(m[1]), Number(m[2]), Number(m[3])] : null;
}

function isNewer(latest: number[], current: number[]): boolean {
  for (let i = 0; i < 3; i++) {
    const a = latest[i] ?? 0;
    const b = current[i] ?? 0;
    if (a !== b) return a > b;
  }
  return false;
}

function readSkip(): string | null {
  try {
    return localStorage.getItem(SKIP_KEY);
  } catch {
    return null;
  }
}

/** Parses the GitHub "latest release" answer; anything unexpected means "no update info". */
function parseRelease(data: unknown): ReleaseInfo | null {
  if (!data || typeof data !== "object") return null;
  const d = data as Record<string, unknown>;
  if (typeof d.tag_name !== "string" || typeof d.html_url !== "string") return null;
  if (d.draft === true || d.prerelease === true) return null;
  const assets = Array.isArray(d.assets) ? (d.assets as Record<string, unknown>[]) : [];
  const setup = assets.find(
    (a) => typeof a.name === "string" && /setup.*x64\.exe$/i.test(a.name) && typeof a.browser_download_url === "string",
  );
  return {
    tag: d.tag_name,
    pageUrl: d.html_url,
    notes: typeof d.body === "string" ? d.body.trim() : "",
    setupUrl: setup ? (setup.browser_download_url as string) : null,
  };
}

/**
 * Checks the official GitHub releases once when the app opens and, when a newer version exists,
 * asks whether to update. Installed copies download and open the new setup; portable copies open
 * the release page.
 */
export function UpdateNotice() {
  const [current, setCurrent] = useState<string>("");
  const [release, setRelease] = useState<ReleaseInfo | null>(null);
  const [portable, setPortable] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (import.meta.env.DEV) return;
    let cancelled = false;
    void (async () => {
      try {
        const version = await getVersion();
        const res = await fetch(LATEST_RELEASE_API, { headers: { Accept: "application/vnd.github+json" } });
        if (!res.ok) return;
        const info = parseRelease(await res.json());
        const latest = info ? parseVersion(info.tag) : null;
        const mine = parseVersion(version);
        if (cancelled || !info || !latest || !mine || !isNewer(latest, mine)) return;
        if (readSkip() === info.tag) return;
        const kind = await invoke<string>("app_install_kind").catch(() => "portable");
        if (cancelled) return;
        setCurrent(version);
        setPortable(kind !== "installed" || !info.setupUrl);
        setRelease(info);
      } catch {
        // No internet or GitHub unavailable: just skip the check.
      }
    })();
    return () => {
      cancelled = true;
    };
  }, []);

  if (!release) return null;

  const close = () => setRelease(null);
  const skip = () => {
    try {
      localStorage.setItem(SKIP_KEY, release.tag);
    } catch {
      // ignore
    }
    close();
  };
  const update = async () => {
    setError(null);
    if (portable || !release.setupUrl) {
      try {
        await invoke("app_open_release_page", { url: release.pageUrl });
        close();
      } catch (e) {
        setError(String(e));
      }
      return;
    }
    setBusy(true);
    try {
      await invoke("app_update_install", { url: release.setupUrl, version: release.tag });
    } catch (e) {
      setError(String(e));
      setBusy(false);
    }
  };

  return (
    <div className="fixed inset-0 z-[60] flex items-center justify-center bg-black/75 p-4 backdrop-blur-sm">
      <div className="w-full max-w-lg space-y-4 rounded-2xl border border-sky-500/40 bg-zinc-900 p-5 text-xs shadow-2xl">
        <div className="flex items-start justify-between gap-3">
          <div className="flex items-center gap-2.5">
            <div className="flex h-9 w-9 shrink-0 items-center justify-center rounded-xl bg-sky-500/15 text-sky-400">
              <Sparkles className="h-5 w-5" />
            </div>
            <div>
              <h3 className="text-sm font-semibold text-zinc-100">
                <span>Nova versão disponível</span> <code className="font-mono text-sky-300">{release.tag}</code>
              </h3>
              <p className="mt-0.5 text-[11px] text-zinc-400">
                <span>Você está usando a versão</span> <code className="font-mono text-zinc-300">v{current}</code>
              </p>
            </div>
          </div>
          <button
            type="button"
            onClick={close}
            disabled={busy}
            className="rounded-lg p-1 text-zinc-500 hover:bg-zinc-800 hover:text-zinc-200 disabled:opacity-40"
            title="Fechar"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        {release.notes && (
          <div className="max-h-56 overflow-y-auto whitespace-pre-wrap rounded-xl border border-zinc-800 bg-zinc-950/60 p-3 text-[11px] leading-relaxed text-zinc-300">
            {release.notes}
          </div>
        )}

        <p className="text-[11px] text-zinc-400">
          {portable
            ? "Você está usando a versão portátil. A página da nova versão será aberta no navegador para você baixar."
            : "O instalador da nova versão será baixado e aberto. O GTA Studio fecha para a atualização ser instalada."}
        </p>

        {error && (
          <p className="rounded-lg border border-red-500/40 bg-red-500/10 p-2 text-[11px] text-red-300">{error}</p>
        )}

        <div className="flex flex-wrap items-center justify-end gap-2">
          <button
            type="button"
            onClick={skip}
            disabled={busy}
            className="rounded-lg px-3 py-1.5 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-200 disabled:opacity-40"
          >
            Pular esta versão
          </button>
          <button
            type="button"
            onClick={close}
            disabled={busy}
            className="rounded-lg border border-zinc-700 px-3 py-1.5 text-zinc-200 hover:bg-zinc-800 disabled:opacity-40"
          >
            Agora não
          </button>
          <button
            type="button"
            onClick={() => void update()}
            disabled={busy}
            className="flex items-center gap-1.5 rounded-lg bg-sky-600 px-3 py-1.5 font-semibold text-white hover:bg-sky-500 disabled:opacity-60"
          >
            {busy ? <Loader2 className="h-3.5 w-3.5 animate-spin" /> : <Download className="h-3.5 w-3.5" />}
            {busy ? "Baixando atualização…" : "Atualizar agora"}
          </button>
        </div>
      </div>
    </div>
  );
}
