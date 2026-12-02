import { useCallback, useEffect, useRef, useState } from "react";
import { open, save } from "../i18n/dialog";
import { audioApi } from "../api/audioApi";
import type { ModLoaderSaveResult } from "../api/modloaderApi";
import type { GxtAudioEntry } from "../types/gxtCatalog";

interface UseGxtVoicePlayerOptions {
  notify: (kind: "ok" | "err", msg: string) => void;
  onModLoaderSaved: (res: ModLoaderSaveResult) => void;
}

function cacheKeyFor(entry: GxtAudioEntry): string {
  return entry.t === "sfx"
    ? `sfx:SCRIPT:${entry.b}:${entry.s}`
    : `stream:CUTSCENE:${entry.tr}`;
}

export function useGxtVoicePlayer({
  notify,
  onModLoaderSaved,
}: UseGxtVoicePlayerOptions) {
  const audioRef = useRef<HTMLAudioElement | null>(null);
  const stopTimerRef = useRef<number | null>(null);
  const urlCacheRef = useRef<Map<string, string>>(new Map());

  const [playingId, setPlayingId] = useState<string | null>(null);
  const [loadingId, setLoadingId] = useState<string | null>(null);
  const [busyImportId, setBusyImportId] = useState<string | null>(null);
  const [dubbedCacheKeys, setDubbedCacheKeys] = useState<Record<string, boolean>>({});

  const clearStopTimer = useCallback(() => {
    if (stopTimerRef.current !== null) {
      window.clearTimeout(stopTimerRef.current);
      stopTimerRef.current = null;
    }
  }, []);

  const stop = useCallback(() => {
    clearStopTimer();
    const el = audioRef.current;
    if (el) {
      el.pause();
    }
    setPlayingId(null);
  }, [clearStopTimer]);

  // Cleanup audio & Blob URLs on unmount
  useEffect(() => {
    const el = new Audio();
    el.addEventListener("ended", () => {
      setPlayingId(null);
    });
    el.addEventListener("error", () => {
      setPlayingId(null);
    });
    audioRef.current = el;

    return () => {
      if (stopTimerRef.current !== null) {
        window.clearTimeout(stopTimerRef.current);
      }
      el.pause();
      el.src = "";
      for (const u of urlCacheRef.current.values()) {
        URL.revokeObjectURL(u);
      }
      urlCacheRef.current.clear();
    };
  }, []);

  const getOrLoadAudioUrl = useCallback(async (entry: GxtAudioEntry): Promise<string> => {
    const key = cacheKeyFor(entry);
    const cached = urlCacheRef.current.get(key);
    if (cached) return cached;

    let buf: ArrayBuffer;
    let mime: string;
    if (entry.t === "sfx") {
      buf = await audioApi.getSfxSoundWav("SCRIPT", entry.b, entry.s);
      mime = "audio/wav";
    } else {
      buf = await audioApi.getStreamTrackOgg("CUTSCENE", entry.tr);
      mime = "audio/ogg";
    }
    const blob = new Blob([buf], { type: mime });
    const url = URL.createObjectURL(blob);
    urlCacheRef.current.set(key, url);
    return url;
  }, []);

  const invalidateCacheKey = useCallback((entry: GxtAudioEntry) => {
    const key = cacheKeyFor(entry);
    const old = urlCacheRef.current.get(key);
    if (old) {
      URL.revokeObjectURL(old);
      urlCacheRef.current.delete(key);
    }
  }, []);

  /**
   * Play a single subtitle line (for SFX plays the whole sound; for Cutscene seeks to start_ms and stops after dur).
   */
  const playLine = useCallback(
    async (playId: string, entry: GxtAudioEntry) => {
      if (playingId === playId) {
        stop();
        return;
      }
      stop();
      setLoadingId(playId);

      try {
        const url = await getOrLoadAudioUrl(entry);
        const el = audioRef.current;
        if (!el) return;

        if (el.src !== url) {
          el.src = url;
          await new Promise<void>((resolve, reject) => {
            const onReady = () => {
              el.removeEventListener("loadedmetadata", onReady);
              el.removeEventListener("error", onErr);
              resolve();
            };
            const onErr = () => {
              el.removeEventListener("loadedmetadata", onReady);
              el.removeEventListener("error", onErr);
              reject(new Error("Falha ao decodificar áudio no player."));
            };
            el.addEventListener("loadedmetadata", onReady);
            el.addEventListener("error", onErr);
            el.load();
          });
        }

        clearStopTimer();
        if (entry.t === "cut") {
          const startSec = Math.max(0, entry.ms / 1000 - 0.05);
          el.currentTime = startSec;
          await el.play();
          setPlayingId(playId);
          const stopAfterMs = Math.max(400, entry.dur + 200);
          stopTimerRef.current = window.setTimeout(() => {
            el.pause();
            setPlayingId((cur) => (cur === playId ? null : cur));
            stopTimerRef.current = null;
          }, stopAfterMs);
        } else {
          el.currentTime = 0;
          await el.play();
          setPlayingId(playId);
        }
      } catch (e) {
        notify("err", `Não foi possível reproduzir o áudio: ${e}`);
        setPlayingId(null);
      } finally {
        setLoadingId((cur) => (cur === playId ? null : cur));
      }
    },
    [playingId, stop, getOrLoadAudioUrl, clearStopTimer, notify]
  );

  /**
   * Play an entire cutscene track from the beginning.
   */
  const playFullCutscene = useCallback(
    async (track1: number, cutsceneName: string) => {
      const playId = `fullcut:${track1}`;
      if (playingId === playId) {
        stop();
        return;
      }
      stop();
      setLoadingId(playId);
      try {
        const entry: GxtAudioEntry = {
          t: "cut",
          tr: track1,
          cn: cutsceneName,
          ms: 0,
          dur: 0,
        };
        const url = await getOrLoadAudioUrl(entry);
        const el = audioRef.current;
        if (!el) return;
        if (el.src !== url) {
          el.src = url;
        }
        el.currentTime = 0;
        clearStopTimer();
        await el.play();
        setPlayingId(playId);
      } catch (e) {
        notify("err", `Falha ao tocar cutscene ${cutsceneName}: ${e}`);
        setPlayingId(null);
      } finally {
        setLoadingId((cur) => (cur === playId ? null : cur));
      }
    },
    [playingId, stop, getOrLoadAudioUrl, clearStopTimer, notify]
  );

  /**
   * Export the original voice line (.wav for SFX/SCRIPT, .ogg for CUTSCENE track).
   */
  const exportVoice = useCallback(
    async (entry: GxtAudioEntry, keyLabel: string) => {
      try {
        const safeName = keyLabel.replace(/[^a-zA-Z0-9_-]/g, "_");
        const isSfx = entry.t === "sfx";
        const defaultName = isSfx
          ? `${safeName}_SCRIPT_B${String(entry.b).padStart(3, "0")}_S${String(entry.s).padStart(3, "0")}.wav`
          : `CUTSCENE_${entry.cn}_Track${String(entry.tr).padStart(3, "0")}.ogg`;

        const destPath = await save({
          defaultPath: defaultName,
          filters: isSfx
            ? [{ name: "WAV Audio", extensions: ["wav"] }]
            : [{ name: "OGG Vorbis Audio", extensions: ["ogg"] }],
        });
        if (!destPath) return;

        const msg = await audioApi.exportItem({
          kind: isSfx ? "sfx" : "stream",
          archiveName: isSfx ? "SCRIPT" : "CUTSCENE",
          bankOrTrack1based: isSfx ? entry.b : entry.tr,
          sound1based: isSfx ? entry.s : null,
          destPath,
        });
        notify("ok", msg);
      } catch (e) {
        notify("err", `Falha ao exportar áudio: ${e}`);
      }
    },
    [notify]
  );

  /**
   * Import a custom dubbing file (.wav/.mp3/.ogg/.flac) and save it safely into ModLoader.
   */
  const importVoiceToModLoader = useCallback(
    async (importId: string, entry: GxtAudioEntry, label: string) => {
      try {
        const picked = await open({
          multiple: false,
          title:
            entry.t === "sfx"
              ? `Importar dublagem para ${label} (SFX/SCRIPT)`
              : `Importar áudio dublado da Cutscene ${entry.cn} (Track #${entry.tr})`,
          filters: [
            {
              name: "Arquivos de Áudio",
              extensions: ["wav", "mp3", "ogg", "flac", "m4a", "aac"],
            },
          ],
        });
        if (!picked || typeof picked !== "string") return;

        setBusyImportId(importId);
        const isSfx = entry.t === "sfx";
        const prepared = await audioApi.prepareImport({
          kind: isSfx ? "sfx" : "stream",
          archiveName: isSfx ? "SCRIPT" : "CUTSCENE",
          bankOrTrack1based: isSfx ? entry.b : entry.tr,
          sound1based: isSfx ? entry.s : null,
          sourcePath: picked,
          targetSampleRate: null,
        });
        const saved = await audioApi.applyImportToModLoader();

        // Invalidate cached audio so pressing Play immediately plays the new dub!
        invalidateCacheKey(entry);
        setDubbedCacheKeys((prev) => ({ ...prev, [cacheKeyFor(entry)]: true }));
        onModLoaderSaved(saved);
        notify(
          "ok",
          `Dublagem importada no ModLoader (${prepared.duration_secs.toFixed(1)}s · ${prepared.converter_used})!`
        );
      } catch (e) {
        notify("err", `Falha ao importar dublagem: ${e}`);
      } finally {
        setBusyImportId((cur) => (cur === importId ? null : cur));
      }
    },
    [invalidateCacheKey, notify, onModLoaderSaved]
  );

  const isDubbed = useCallback(
    (entry: GxtAudioEntry) => Boolean(dubbedCacheKeys[cacheKeyFor(entry)]),
    [dubbedCacheKeys]
  );

  return {
    playingId,
    loadingId,
    busyImportId,
    playLine,
    playFullCutscene,
    stop,
    exportVoice,
    importVoiceToModLoader,
    isDubbed,
  };
}
