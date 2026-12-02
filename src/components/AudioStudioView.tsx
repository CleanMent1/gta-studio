import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { confirmGameWrite } from "../lib/gameWriteConfirm";
import { open, save } from "../i18n/dialog";
import {
  AlertTriangle,
  CheckCircle2,
  ChevronDown,
  ChevronRight,
  Download,
  Folder,
  FolderOpen,
  FolderSearch,
  Headphones,
  Loader2,
  Music,
  Package,
  Pause,
  Play,
  Radio,
  RefreshCw,
  Repeat,
  Save,
  Search,
  ShieldCheck,
  Square,
  Upload,
  Volume2,
  Waves,
} from "lucide-react";
import {
  audioApi,
  type AudioLibraryCatalog,
  type AudioSfxBank,
  type AudioSfxSound,
  type AudioStreamTrack,
  type PreparedAudioImport,
} from "../api/audioApi";
import type { ModLoaderSaveResult } from "../api/modloaderApi";

interface AudioStudioViewProps {
  isActive?: boolean;
  gtaRootDir: string | null;
  loadingGtaFolder: boolean;
  onPickGlobalGtaFolder: () => void;
  onModLoaderSaved: (res: ModLoaderSaveResult) => void;
  onOpenIntegrity?: (cat: "data" | "models_txd" | "audio" | "all") => void;
  notify: (kind: "ok" | "err", text: string) => void;
}

type SelectedAudioItem =
  | {
      kind: "sfx";
      archiveName: string;
      archiveDesc: string | null;
      bank: AudioSfxBank;
      sound: AudioSfxSound;
    }
  | {
      kind: "stream";
      archiveName: string;
      archiveDesc: string | null;
      track: AudioStreamTrack;
    };

type FilterMode = "all" | "sfx" | "stream" | "named";

const ANY_AUDIO_EXTENSIONS = [
  "mp3",
  "wav",
  "ogg",
  "flac",
  "m4a",
  "aac",
  "wma",
  "opus",
  "aiff",
  "aif",
  "webm",
  "mp4",
];

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

function formatDuration(sec: number): string {
  if (!Number.isFinite(sec) || sec <= 0) return "0:00";
  const m = Math.floor(sec / 60);
  const s = Math.floor(sec % 60);
  const tenths = Math.floor((sec % 1) * 10);
  return m > 0 ? `${m}:${String(s).padStart(2, "0")}` : `0:${String(s).padStart(2, "0")}.${tenths}`;
}

export function AudioStudioView({
  isActive = true,
  gtaRootDir,
  loadingGtaFolder,
  onPickGlobalGtaFolder,
  onModLoaderSaved,
  onOpenIntegrity,
  notify,
}: AudioStudioViewProps) {
  const [catalog, setCatalog] = useState<AudioLibraryCatalog | null>(null);
  const [loadingCatalog, setLoadingCatalog] = useState(false);

  // Tree expansion states
  const [sfxSectionOpen, setSfxSectionOpen] = useState(true);
  const [streamSectionOpen, setStreamSectionOpen] = useState(true);
  const [expandedArchives, setExpandedArchives] = useState<Set<string>>(
    () => new Set(["sfx:GENRL"]),
  );
  const [expandedBanks, setExpandedBanks] = useState<Set<string>>(new Set());
  const [bankSoundsCache, setBankSoundsCache] = useState<Record<string, AudioSfxSound[]>>({});
  const [loadingBankKey, setLoadingBankKey] = useState<string | null>(null);

  // Filters
  const [filterMode, setFilterMode] = useState<FilterMode>("all");
  const [searchQuery, setSearchQuery] = useState("");
  const [autoPlayOnSelect, setAutoPlayOnSelect] = useState(true);

  // Selection & Audio Player state
  const [selected, setSelected] = useState<SelectedAudioItem | null>(null);
  const [loadingAudio, setLoadingAudio] = useState(false);
  const [audioUrl, setAudioUrl] = useState<string | null>(null);
  const [playingSource, setPlayingSource] = useState<"original" | "converted">("original");
  const [isPlaying, setIsPlaying] = useState(false);
  const [loopEnabled, setLoopEnabled] = useState(false);
  const [volume, setVolume] = useState(0.85);
  const [currentTime, setCurrentTime] = useState(0);
  const [duration, setDuration] = useState(0);
  const [waveformPeaks, setWaveformPeaks] = useState<number[]>([]);

  // Import & Auto-Convert state
  const [targetRateMode, setTargetRateMode] = useState<string>("original");
  const [converting, setConverting] = useState(false);
  const [preparedImport, setPreparedImport] = useState<PreparedAudioImport | null>(null);
  const [applyingImport, setApplyingImport] = useState(false);

  const audioElRef = useRef<HTMLAudioElement | null>(null);
  const waveformCanvasRef = useRef<HTMLCanvasElement | null>(null);
  const originalBlobUrlRef = useRef<string | null>(null);
  const convertedBlobUrlRef = useRef<string | null>(null);

  const loadLibrary = useCallback(async () => {
    setLoadingCatalog(true);
    try {
      const data = await audioApi.scanLibrary();
      setCatalog(data);
    } catch (e) {
      notify("err", String(e));
    } finally {
      setLoadingCatalog(false);
    }
  }, [notify]);

  useEffect(() => {
    if (isActive) {
      loadLibrary();
    }
  }, [isActive, gtaRootDir, loadLibrary]);

  // Pause audio if user leaves the Audio tab
  useEffect(() => {
    if (!isActive && audioElRef.current && !audioElRef.current.paused) {
      audioElRef.current.pause();
    }
  }, [isActive]);

  // Cleanup blob URLs on unmount
  useEffect(() => {
    return () => {
      if (originalBlobUrlRef.current) URL.revokeObjectURL(originalBlobUrlRef.current);
      if (convertedBlobUrlRef.current) URL.revokeObjectURL(convertedBlobUrlRef.current);
    };
  }, []);

  // Compute waveform peaks from raw WAV/OGG ArrayBuffer via Web Audio API
  const computeWaveform = useCallback(async (buf: ArrayBuffer) => {
    try {
      const Ctx = window.AudioContext || (window as unknown as { webkitAudioContext: typeof AudioContext }).webkitAudioContext;
      const ctx = new Ctx();
      const decoded = await ctx.decodeAudioData(buf.slice(0));
      const ch = decoded.getChannelData(0);
      const bars = 120;
      const step = Math.max(1, Math.floor(ch.length / bars));
      const peaks: number[] = [];
      for (let i = 0; i < bars; i++) {
        let max = 0;
        const start = i * step;
        const end = Math.min(ch.length, start + step);
        for (let j = start; j < end; j++) {
          const v = Math.abs(ch[j]);
          if (v > max) max = v;
        }
        peaks.push(max);
      }
      setWaveformPeaks(peaks);
      await ctx.close();
    } catch {
      setWaveformPeaks([]);
    }
  }, []);

  // Render waveform canvas + playhead
  useEffect(() => {
    const canvas = waveformCanvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    const w = canvas.width;
    const h = canvas.height;
    ctx.clearRect(0, 0, w, h);

    // Subtle grid baseline
    ctx.fillStyle = "#09090b";
    ctx.fillRect(0, 0, w, h);
    ctx.strokeStyle = "rgba(63, 63, 70, 0.45)";
    ctx.beginPath();
    ctx.moveTo(0, h / 2);
    ctx.lineTo(w, h / 2);
    ctx.stroke();

    if (waveformPeaks.length === 0) return;

    const progress = duration > 0 ? Math.min(1, currentTime / duration) : 0;
    const barW = w / waveformPeaks.length;
    for (let i = 0; i < waveformPeaks.length; i++) {
      const amp = Math.max(0.05, waveformPeaks[i]);
      const barH = amp * (h - 14);
      const x = i * barW;
      const y = (h - barH) / 2;
      const played = i / waveformPeaks.length <= progress;
      ctx.fillStyle =
        playingSource === "converted"
          ? played
            ? "#34d399"
            : "rgba(52, 211, 153, 0.3)"
          : played
            ? "#f59e0b"
            : "rgba(245, 158, 11, 0.28)";
      ctx.fillRect(x + 1, y, Math.max(1.5, barW - 2), barH);
    }

    // Playhead cursor
    if (duration > 0) {
      const px = progress * w;
      ctx.strokeStyle = playingSource === "converted" ? "#6ee7b7" : "#fbbf24";
      ctx.lineWidth = 2;
      ctx.beginPath();
      ctx.moveTo(px, 0);
      ctx.lineTo(px, h);
      ctx.stroke();
    }
  }, [waveformPeaks, currentTime, duration, playingSource]);

  const loadAudioBufferIntoPlayer = useCallback(
    async (
      buf: ArrayBuffer,
      mime: string,
      source: "original" | "converted",
      shouldAutoPlay: boolean,
    ) => {
      const blob = new Blob([buf], { type: mime });
      const url = URL.createObjectURL(blob);
      if (source === "original") {
        if (originalBlobUrlRef.current) URL.revokeObjectURL(originalBlobUrlRef.current);
        originalBlobUrlRef.current = url;
      } else {
        if (convertedBlobUrlRef.current) URL.revokeObjectURL(convertedBlobUrlRef.current);
        convertedBlobUrlRef.current = url;
      }
      setPlayingSource(source);
      setAudioUrl(url);
      setCurrentTime(0);
      setDuration(0);
      computeWaveform(buf);

      // Trigger playback once audio element updates
      if (shouldAutoPlay) {
        requestAnimationFrame(() => {
          const el = audioElRef.current;
          if (el) {
            el.currentTime = 0;
            el.volume = volume;
            el.play().catch(() => {});
          }
        });
      }
    },
    [computeWaveform, volume],
  );

  const toggleArchive = (key: string) => {
    setExpandedArchives((prev) => {
      const next = new Set(prev);
      if (next.has(key)) next.delete(key);
      else next.add(key);
      return next;
    });
  };

  const toggleBank = async (archiveName: string, bank: AudioSfxBank) => {
    const key = `${archiveName}:${bank.bank_index_1based}`;
    const alreadyOpen = expandedBanks.has(key);
    setExpandedBanks((prev) => {
      const next = new Set(prev);
      if (alreadyOpen) next.delete(key);
      else next.add(key);
      return next;
    });

    if (!alreadyOpen && !bankSoundsCache[key]) {
      setLoadingBankKey(key);
      try {
        const sounds = await audioApi.listSfxBank(archiveName, bank.bank_index_1based);
        setBankSoundsCache((prev) => ({ ...prev, [key]: sounds }));
      } catch (e) {
        notify("err", String(e));
      } finally {
        setLoadingBankKey(null);
      }
    }
  };

  const handleSelectSfxSound = async (
    archiveName: string,
    archiveDesc: string | null,
    bank: AudioSfxBank,
    sound: AudioSfxSound,
  ) => {
    setSelected({ kind: "sfx", archiveName, archiveDesc, bank, sound });
    setPreparedImport(null);
    setLoadingAudio(true);
    try {
      const wavBuf = await audioApi.getSfxSoundWav(
        archiveName,
        bank.bank_index_1based,
        sound.sound_index_1based,
      );
      await loadAudioBufferIntoPlayer(wavBuf, "audio/wav", "original", autoPlayOnSelect);
    } catch (e) {
      notify("err", String(e));
    } finally {
      setLoadingAudio(false);
    }
  };

  const handleSelectStreamTrack = async (
    archiveName: string,
    archiveDesc: string | null,
    track: AudioStreamTrack,
  ) => {
    setSelected({ kind: "stream", archiveName, archiveDesc, track });
    setPreparedImport(null);
    setLoadingAudio(true);
    try {
      const oggBuf = await audioApi.getStreamTrackOgg(
        archiveName,
        track.track_index_1based,
      );
      await loadAudioBufferIntoPlayer(oggBuf, "audio/ogg", "original", autoPlayOnSelect);
    } catch (e) {
      notify("err", String(e));
    } finally {
      setLoadingAudio(false);
    }
  };

  const handleExportSelected = async () => {
    if (!selected) return;
    const defaultName =
      selected.kind === "sfx"
        ? `${selected.archiveName}_${selected.bank.official_name}_${selected.sound.official_name}`
        : `${selected.archiveName}_${selected.track.official_name}`;
    const ext = selected.kind === "sfx" ? "wav" : "ogg";
    const dest = await save({
      title: `Exportar áudio (${ext.toUpperCase()})`,
      defaultPath: defaultName,
      filters: [
        {
          name: selected.kind === "sfx" ? "WAV PCM Mono" : "Ogg Vorbis",
          extensions: [ext],
        },
      ],
    });
    if (!dest) return;
    try {
      const msg = await audioApi.exportItem({
        kind: selected.kind,
        archiveName: selected.archiveName,
        bankOrTrack1based:
          selected.kind === "sfx"
            ? selected.bank.bank_index_1based
            : selected.track.track_index_1based,
        sound1based: selected.kind === "sfx" ? selected.sound.sound_index_1based : null,
        destPath: dest,
      });
      notify("ok", msg);
    } catch (e) {
      notify("err", String(e));
    }
  };

  const handlePickImportFile = async () => {
    if (!selected) return;
    const picked = await open({
      title: "Selecionar qualquer arquivo de áudio para importar e converter",
      filters: [
        { name: "Qualquer Áudio", extensions: ANY_AUDIO_EXTENSIONS },
        { name: "Todos os arquivos", extensions: ["*"] },
      ],
    });
    if (typeof picked !== "string") return;

    setConverting(true);
    try {
      const targetSampleRate =
        selected.kind === "sfx"
          ? targetRateMode === "original"
            ? selected.sound.sample_rate
            : targetRateMode === "source"
              ? null
              : Number(targetRateMode) || selected.sound.sample_rate
          : null;

      const prep = await audioApi.prepareImport({
        kind: selected.kind,
        archiveName: selected.archiveName,
        bankOrTrack1based:
          selected.kind === "sfx"
            ? selected.bank.bank_index_1based
            : selected.track.track_index_1based,
        sound1based: selected.kind === "sfx" ? selected.sound.sound_index_1based : null,
        sourcePath: picked,
        targetSampleRate,
      });
      setPreparedImport(prep);
      const previewBuf = await audioApi.getPreparedPreview();
      await loadAudioBufferIntoPlayer(previewBuf, prep.mime_type, "converted", true);
      notify(
        "ok",
        `Áudio convertido para ${prep.target_format_label} — ouça o preview e escolha Salvar no Jogo ou Salvar no ModLoader!`,
      );
    } catch (e) {
      notify("err", String(e));
    } finally {
      setConverting(false);
    }
  };

  const handleSwitchPreview = (which: "original" | "converted") => {
    const url =
      which === "original"
        ? originalBlobUrlRef.current
        : convertedBlobUrlRef.current;
    if (!url) return;
    setPlayingSource(which);
    setAudioUrl(url);
    requestAnimationFrame(() => {
      const el = audioElRef.current;
      if (el) {
        el.currentTime = 0;
        el.play().catch(() => {});
      }
    });
  };

  const handleApplyToGame = async () => {
    if (!preparedImport || !selected) return;
    setApplyingImport(true);
    try {
      const msg = await audioApi.applyImportToGame();
      notify("ok", msg);
      // Reload bank cache & current audio so player reflects the saved sound immediately
      if (selected.kind === "sfx") {
        const key = `${selected.archiveName}:${selected.bank.bank_index_1based}`;
        const refreshedSounds = await audioApi.listSfxBank(
          selected.archiveName,
          selected.bank.bank_index_1based,
        );
        setBankSoundsCache((prev) => ({ ...prev, [key]: refreshedSounds }));
        const updatedSound = refreshedSounds.find(
          (s) => s.sound_index_1based === selected.sound.sound_index_1based,
        );
        if (updatedSound) {
          await handleSelectSfxSound(
            selected.archiveName,
            selected.archiveDesc,
            selected.bank,
            updatedSound,
          );
        }
      } else {
        await loadLibrary();
        await handleSelectStreamTrack(
          selected.archiveName,
          selected.archiveDesc,
          selected.track,
        );
      }
      setPreparedImport(null);
    } catch (e) {
      notify("err", String(e));
    } finally {
      setApplyingImport(false);
    }
  };

  const handleApplyToModLoader = async () => {
    if (!preparedImport || !selected) return;
    setApplyingImport(true);
    try {
      const res = await audioApi.applyImportToModLoader();
      onModLoaderSaved(res);
      if (selected.kind === "sfx") {
        const key = `${selected.archiveName}:${selected.bank.bank_index_1based}`;
        const refreshedSounds = await audioApi.listSfxBank(
          selected.archiveName,
          selected.bank.bank_index_1based,
        );
        setBankSoundsCache((prev) => ({ ...prev, [key]: refreshedSounds }));
      }
      await loadLibrary();
    } catch (e) {
      notify("err", String(e));
    } finally {
      setApplyingImport(false);
    }
  };

  // Filtered SFX & Stream trees
  const q = searchQuery.trim().toLowerCase();

  const filteredSfx = useMemo(() => {
    if (!catalog || filterMode === "stream") return [];
    return catalog.sfx_archives
      .map((arc) => {
        const arcMatches =
          !q ||
          arc.name.toLowerCase().includes(q) ||
          (arc.description?.toLowerCase().includes(q) ?? false);
        const banks = arc.banks.filter((b) => {
          if (filterMode === "named" && !b.community_name) return false;
          if (!q || arcMatches) return true;
          if (b.official_name.toLowerCase().includes(q)) return true;
          if (b.community_name?.toLowerCase().includes(q)) return true;
          const cached = bankSoundsCache[`${arc.name}:${b.bank_index_1based}`];
          if (
            cached?.some(
              (s) =>
                s.official_name.toLowerCase().includes(q) ||
                (s.community_name?.toLowerCase().includes(q) ?? false),
            )
          ) {
            return true;
          }
          return false;
        });
        return { ...arc, banks };
      })
      .filter((arc) => arc.banks.length > 0);
  }, [catalog, filterMode, q, bankSoundsCache]);

  const filteredStreams = useMemo(() => {
    if (!catalog || filterMode === "sfx") return [];
    return catalog.stream_archives
      .map((arc) => {
        const arcMatches =
          !q ||
          arc.name.toLowerCase().includes(q) ||
          (arc.description?.toLowerCase().includes(q) ?? false);
        const tracks = arc.tracks.filter((t) => {
          if (filterMode === "named" && !t.community_name) return false;
          if (!q || arcMatches) return true;
          return (
            t.official_name.toLowerCase().includes(q) ||
            (t.community_name?.toLowerCase().includes(q) ?? false)
          );
        });
        return { ...arc, tracks };
      })
      .filter((arc) => arc.tracks.length > 0);
  }, [catalog, filterMode, q]);

  const totalBanks = useMemo(
    () => catalog?.sfx_archives.reduce((acc, a) => acc + a.bank_count, 0) ?? 0,
    [catalog],
  );
  const totalTracks = useMemo(
    () => catalog?.stream_archives.reduce((acc, a) => acc + a.track_count, 0) ?? 0,
    [catalog],
  );

  if (!gtaRootDir) {
    return (
      <div className="flex flex-1 flex-col items-center justify-center gap-3 bg-zinc-950 p-6 text-center">
        <div className="flex h-12 w-12 items-center justify-center rounded-2xl border border-amber-500/40 bg-amber-500/15 text-amber-300">
          <Headphones className="h-6 w-6" />
        </div>
        <h2 className="text-base font-bold text-zinc-100">
          Estúdio de Áudio do GTA San Andreas
        </h2>
        <p className="max-w-md text-xs text-zinc-400">
          Selecione primeiro a <strong>Pasta do GTA</strong> no topo para navegar pelos
          bancos <code>audio/SFX/</code> (GENRL, FEET, PAIN_A, SCRIPT...) e rádios{" "}
          <code>audio/streams/</code> com nomes da comunidade, ouvir os áudios e importar
          qualquer arquivo com conversão automática.
        </p>
        <button
          disabled={loadingGtaFolder}
          onClick={onPickGlobalGtaFolder}
          className="mt-1 flex items-center gap-1.5 rounded-lg bg-amber-500 px-4 py-2 text-xs font-bold text-zinc-950 hover:bg-amber-400 disabled:opacity-40"
        >
          <FolderSearch className="h-4 w-4" />
          {loadingGtaFolder ? "Indexando..." : "Selecionar Pasta do GTA"}
        </button>
      </div>
    );
  }

  return (
    <div className="flex min-h-0 flex-1 flex-col bg-zinc-950 text-zinc-100">
      {/* Hidden native HTMLAudioElement powering playback */}
      <audio
        ref={audioElRef}
        src={audioUrl ?? undefined}
        loop={loopEnabled}
        onPlay={() => setIsPlaying(true)}
        onPause={() => setIsPlaying(false)}
        onEnded={() => setIsPlaying(false)}
        onLoadedMetadata={(e) => {
          const el = e.currentTarget;
          el.volume = volume;
          setDuration(el.duration || 0);
        }}
        onTimeUpdate={(e) => setCurrentTime(e.currentTarget.currentTime)}
      />

      {/* Top Ribbon */}
      <div className="flex flex-wrap items-center justify-between gap-2 border-b border-zinc-800 bg-zinc-900/75 px-4 py-2">
        <div className="flex items-center gap-2.5">
          <div className="flex h-8 w-8 items-center justify-center rounded-lg border border-amber-500/40 bg-amber-500/15 text-amber-300">
            <Headphones className="h-4 w-4" />
          </div>
          <div>
            <div className="flex flex-wrap items-center gap-2 text-sm font-bold text-zinc-100">
              Estúdio de Áudio (SFX &amp; Streams)
              <span className="rounded-full border border-zinc-700 bg-zinc-800 px-2 py-0.5 font-mono text-[10px] text-zinc-300">
                {catalog?.sfx_archives.length ?? 0} SFX ({totalBanks} bancos)
              </span>
              <span className="rounded-full border border-sky-500/35 bg-sky-500/10 px-2 py-0.5 font-mono text-[10px] text-sky-300">
                {catalog?.stream_archives.length ?? 0} Streams ({totalTracks} faixas)
              </span>
            </div>
            <div className="font-mono text-[10px] text-zinc-400">
              Padrões nativos: SFX = WAV PCM 16-bit Mono · Streams = Ogg Vorbis Estéreo
              {catalog?.ffmpeg_available
                ? " · Conversor Universal (Symphonia + FFmpeg ativo)"
                : " · Conversor Nativo (Symphonia)"}
            </div>
          </div>
        </div>

        <div className="flex flex-wrap items-center gap-2 text-xs">
          <label className="flex items-center gap-1.5 text-[11px] text-zinc-300">
            <input
              type="checkbox"
              checked={autoPlayOnSelect}
              onChange={(e) => setAutoPlayOnSelect(e.target.checked)}
              className="accent-amber-500"
            />
            Tocar ao clicar
          </label>
          {onOpenIntegrity && (
            <button
              onClick={() => onOpenIntegrity("audio")}
              title="Comparar arquivos de áudio (SFX, STREAMS, CONFIG) com a instalação original limpa"
              className="flex items-center gap-1 rounded-md border border-emerald-500/30 bg-emerald-500/10 px-2.5 py-1.5 text-emerald-300 hover:bg-emerald-500/20"
            >
              <ShieldCheck className="h-3.5 w-3.5" />
              Integridade do Áudio
            </button>
          )}
          <button
            onClick={loadLibrary}
            disabled={loadingCatalog}
            className="flex items-center gap-1 rounded-md border border-zinc-700 bg-zinc-900 px-2.5 py-1.5 text-zinc-200 hover:bg-zinc-800 disabled:opacity-40"
          >
            <RefreshCw className={`h-3.5 w-3.5 ${loadingCatalog ? "animate-spin" : ""}`} />
            Atualizar
          </button>
        </div>
      </div>

      {/* Main 2-Column Workspace */}
      <div className="flex min-h-0 flex-1 overflow-hidden">
        {/* LEFT COLUMN: Hierarchical Audio Tree */}
        <aside className="flex w-[440px] shrink-0 flex-col border-r border-zinc-800 bg-zinc-950">
          <div className="space-y-2 border-b border-zinc-800 bg-zinc-900/40 p-2.5">
            <div className="relative">
              <Search className="pointer-events-none absolute left-2.5 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-zinc-500" />
              <input
                value={searchQuery}
                onChange={(e) => setSearchQuery(e.target.value)}
                placeholder="Buscar Bank_137, Sirene, Desert Eagle, K-DST, Dr. Dre..."
                className="w-full rounded-md border border-zinc-800 bg-zinc-950 py-1.5 pl-8 pr-3 text-xs text-zinc-100 placeholder-zinc-500 outline-none focus:border-amber-500"
              />
            </div>

            <div className="flex items-center gap-1 text-[11px]">
              {(
                [
                  ["all", "Todos"],
                  ["sfx", "SFX (Bancos)"],
                  ["stream", "Streams / Rádios"],
                  ["named", "Nomeados"],
                ] as const
              ).map(([id, label]) => (
                <button
                  key={id}
                  onClick={() => setFilterMode(id)}
                  className={`rounded-md px-2 py-1 font-medium transition ${
                    filterMode === id
                      ? "bg-amber-500 text-zinc-950"
                      : "border border-zinc-800 bg-zinc-900 text-zinc-400 hover:text-zinc-200"
                  }`}
                >
                  {label}
                </button>
              ))}
            </div>
          </div>

          <div className="min-h-0 flex-1 overflow-y-auto p-2 text-xs">
            {!catalog?.audio_found ? (
              <div className="flex h-full flex-col items-center justify-center gap-2 p-4 text-center text-zinc-500">
                <AlertTriangle className="h-8 w-8 text-amber-500/70" />
                <div className="text-xs font-semibold text-zinc-300">
                  Bibliotecas de áudio não encontradas nesta pasta do GTA
                </div>
                <p className="text-[11px] text-zinc-500">
                  Verifique se existem <code>audio/CONFIG/BankLkup.dat</code>,{" "}
                  <code>audio/SFX/</code> ou <code>audio/streams/</code>.
                </p>
              </div>
            ) : (
              <div className="space-y-1">
                {/* ROOT 1: SFX */}
                {filteredSfx.length > 0 && (
                  <div>
                    <button
                      onClick={() => setSfxSectionOpen((v) => !v)}
                      className="flex w-full items-center gap-1.5 rounded-md bg-zinc-900/70 px-2 py-1.5 text-left font-bold text-amber-300 hover:bg-zinc-900"
                    >
                      {sfxSectionOpen ? (
                        <ChevronDown className="h-3.5 w-3.5" />
                      ) : (
                        <ChevronRight className="h-3.5 w-3.5" />
                      )}
                      <FolderOpen className="h-3.5 w-3.5" />
                      <span>SFX (audio/SFX/)</span>
                      <span className="ml-auto font-mono text-[10px] text-zinc-400">
                        {filteredSfx.length} arq.
                      </span>
                    </button>

                    {sfxSectionOpen && (
                      <div className="mt-1 space-y-0.5 pl-3">
                        {filteredSfx.map((arc) => {
                          const arcKey = `sfx:${arc.name}`;
                          const isOpen = expandedArchives.has(arcKey) || q.length > 0;
                          return (
                            <div key={arcKey}>
                              <button
                                onClick={() => toggleArchive(arcKey)}
                                className="flex w-full items-center gap-1.5 rounded px-1.5 py-1 text-left hover:bg-zinc-900"
                              >
                                {isOpen ? (
                                  <ChevronDown className="h-3 w-3 shrink-0 text-zinc-500" />
                                ) : (
                                  <ChevronRight className="h-3 w-3 shrink-0 text-zinc-500" />
                                )}
                                <Folder className="h-3.5 w-3.5 shrink-0 text-amber-400" />
                                <div className="min-w-0 flex-1">
                                  <div className="flex items-center gap-1.5">
                                    <span className="font-mono font-bold text-zinc-100">
                                      {arc.name}
                                    </span>
                                    <span className="font-mono text-[10px] text-zinc-500">
                                      ({arc.banks.length} bancos · {formatBytes(arc.file_size)})
                                    </span>
                                  </div>
                                  {arc.description && (
                                    <div className="truncate text-[10px] text-zinc-400">
                                      {arc.description}
                                    </div>
                                  )}
                                </div>
                              </button>

                              {isOpen && (
                                <div className="space-y-0.5 pl-4">
                                  {arc.banks.map((bank) => {
                                    const bankKey = `${arc.name}:${bank.bank_index_1based}`;
                                    const bankOpen = expandedBanks.has(bankKey);
                                    const sounds = bankSoundsCache[bankKey];
                                    const isLoadingThis = loadingBankKey === bankKey;
                                    return (
                                      <div key={bankKey}>
                                        <button
                                          onClick={() => toggleBank(arc.name, bank)}
                                          className="flex w-full items-start gap-1.5 rounded px-1.5 py-1 text-left hover:bg-zinc-900/90"
                                        >
                                          {isLoadingThis ? (
                                            <Loader2 className="mt-0.5 h-3 w-3 shrink-0 animate-spin text-amber-400" />
                                          ) : bankOpen ? (
                                            <ChevronDown className="mt-0.5 h-3 w-3 shrink-0 text-zinc-500" />
                                          ) : (
                                            <ChevronRight className="mt-0.5 h-3 w-3 shrink-0 text-zinc-500" />
                                          )}
                                          <Folder className="mt-0.5 h-3.5 w-3.5 shrink-0 text-amber-500/80" />
                                          <div className="min-w-0 flex-1">
                                            <div className="flex items-center gap-1.5">
                                              <span className="font-mono text-[11px] font-semibold text-zinc-200">
                                                {bank.official_name}
                                              </span>
                                              {bank.has_modloader_override && (
                                                <span className="rounded bg-emerald-500/20 px-1 text-[9px] font-bold text-emerald-300">
                                                  ML
                                                </span>
                                              )}
                                              <span className="ml-auto font-mono text-[9px] text-zinc-500">
                                                {formatBytes(bank.pcm_len)}
                                              </span>
                                            </div>
                                            {bank.community_name && (
                                              <div className="truncate text-[10px] text-amber-300/85">
                                                {bank.community_name}
                                              </div>
                                            )}
                                          </div>
                                        </button>

                                        {bankOpen && sounds && (
                                          <div className="space-y-0.5 pl-5 py-0.5">
                                            {sounds.map((snd) => {
                                              const isSel =
                                                selected?.kind === "sfx" &&
                                                selected.archiveName === arc.name &&
                                                selected.bank.bank_index_1based ===
                                                  bank.bank_index_1based &&
                                                selected.sound.sound_index_1based ===
                                                  snd.sound_index_1based;
                                              return (
                                                <button
                                                  key={snd.sound_index_1based}
                                                  onClick={() =>
                                                    handleSelectSfxSound(
                                                      arc.name,
                                                      arc.description,
                                                      bank,
                                                      snd,
                                                    )
                                                  }
                                                  className={`flex w-full items-start gap-1.5 rounded px-2 py-1 text-left transition ${
                                                    isSel
                                                      ? "bg-amber-500/20 text-amber-200 ring-1 ring-amber-500/40"
                                                      : "hover:bg-zinc-900 text-zinc-300"
                                                  }`}
                                                >
                                                  <Volume2 className="mt-0.5 h-3 w-3 shrink-0 text-amber-400" />
                                                  <div className="min-w-0 flex-1">
                                                    <div className="flex items-center gap-1.5">
                                                      <span className="font-mono text-[11px] font-medium">
                                                        {snd.official_name}
                                                      </span>
                                                      {snd.modloader_override_path && (
                                                        <span className="rounded bg-emerald-500/20 px-1 text-[9px] font-bold text-emerald-300">
                                                          ModLoader
                                                        </span>
                                                      )}
                                                      <span className="ml-auto font-mono text-[9px] text-zinc-500">
                                                        {snd.sample_rate}Hz ·{" "}
                                                        {formatDuration(snd.duration_secs)}
                                                      </span>
                                                    </div>
                                                    {snd.community_name && (
                                                      <div className="truncate text-[10px] text-emerald-300/90">
                                                        {snd.community_name}
                                                      </div>
                                                    )}
                                                  </div>
                                                </button>
                                              );
                                            })}
                                          </div>
                                        )}
                                      </div>
                                    );
                                  })}
                                </div>
                              )}
                            </div>
                          );
                        })}
                      </div>
                    )}
                  </div>
                )}

                {/* ROOT 2: STREAMS / RADIOS */}
                {filteredStreams.length > 0 && (
                  <div className="pt-1">
                    <button
                      onClick={() => setStreamSectionOpen((v) => !v)}
                      className="flex w-full items-center gap-1.5 rounded-md bg-zinc-900/70 px-2 py-1.5 text-left font-bold text-sky-300 hover:bg-zinc-900"
                    >
                      {streamSectionOpen ? (
                        <ChevronDown className="h-3.5 w-3.5" />
                      ) : (
                        <ChevronRight className="h-3.5 w-3.5" />
                      )}
                      <Radio className="h-3.5 w-3.5" />
                      <span>STREAMS / Rádios (audio/streams/)</span>
                      <span className="ml-auto font-mono text-[10px] text-zinc-400">
                        {filteredStreams.length} estações
                      </span>
                    </button>

                    {streamSectionOpen && (
                      <div className="mt-1 space-y-0.5 pl-3">
                        {filteredStreams.map((arc) => {
                          const arcKey = `stream:${arc.name}`;
                          const isOpen = expandedArchives.has(arcKey) || q.length > 0;
                          return (
                            <div key={arcKey}>
                              <button
                                onClick={() => toggleArchive(arcKey)}
                                className="flex w-full items-center gap-1.5 rounded px-1.5 py-1 text-left hover:bg-zinc-900"
                              >
                                {isOpen ? (
                                  <ChevronDown className="h-3 w-3 shrink-0 text-zinc-500" />
                                ) : (
                                  <ChevronRight className="h-3 w-3 shrink-0 text-zinc-500" />
                                )}
                                <Folder className="h-3.5 w-3.5 shrink-0 text-sky-400" />
                                <div className="min-w-0 flex-1">
                                  <div className="flex items-center gap-1.5">
                                    <span className="font-mono font-bold text-zinc-100">
                                      {arc.name}
                                    </span>
                                    <span className="font-mono text-[10px] text-zinc-500">
                                      ({arc.tracks.length} faixas · {formatBytes(arc.file_size)})
                                    </span>
                                  </div>
                                  {arc.description && (
                                    <div className="truncate text-[10px] text-sky-300/85">
                                      {arc.description}
                                    </div>
                                  )}
                                </div>
                              </button>

                              {isOpen && (
                                <div className="space-y-0.5 pl-5 py-0.5">
                                  {arc.tracks.map((track) => {
                                    const isSel =
                                      selected?.kind === "stream" &&
                                      selected.archiveName === arc.name &&
                                      selected.track.track_index_1based ===
                                        track.track_index_1based;
                                    return (
                                      <button
                                        key={track.track_index_1based}
                                        onClick={() =>
                                          handleSelectStreamTrack(
                                            arc.name,
                                            arc.description,
                                            track,
                                          )
                                        }
                                        className={`flex w-full items-start gap-1.5 rounded px-2 py-1 text-left transition ${
                                          isSel
                                            ? "bg-sky-500/20 text-sky-200 ring-1 ring-sky-500/40"
                                            : "hover:bg-zinc-900 text-zinc-300"
                                        }`}
                                      >
                                        <Music className="mt-0.5 h-3 w-3 shrink-0 text-sky-400" />
                                        <div className="min-w-0 flex-1">
                                          <div className="flex items-center gap-1.5">
                                            <span className="font-mono text-[11px] font-medium">
                                              {track.official_name}
                                            </span>
                                            {track.modloader_override_path && (
                                              <span className="rounded bg-emerald-500/20 px-1 text-[9px] font-bold text-emerald-300">
                                                ModLoader
                                              </span>
                                            )}
                                            <span className="ml-auto font-mono text-[9px] text-zinc-500">
                                              {formatBytes(track.ogg_len)}
                                            </span>
                                          </div>
                                          {track.community_name && (
                                            <div className="truncate text-[10px] text-sky-300/90">
                                              {track.community_name}
                                            </div>
                                          )}
                                        </div>
                                      </button>
                                    );
                                  })}
                                </div>
                              )}
                            </div>
                          );
                        })}
                      </div>
                    )}
                  </div>
                )}
              </div>
            )}
          </div>
        </aside>

        {/* RIGHT COLUMN: Audio Player, Waveform & Universal Converter/Importer */}
        <main className="flex min-h-0 flex-1 flex-col overflow-y-auto p-5">
          {!selected ? (
            <div className="flex h-full flex-col items-center justify-center gap-3 text-center text-zinc-500">
              <Waves className="h-12 w-12 text-zinc-700" />
              <div className="text-sm font-bold text-zinc-300">
                Selecione um som na hierarquia à esquerda
              </div>
              <p className="max-w-md text-xs text-zinc-500">
                Expanda <strong>SFX → GENRL → Bank_137</strong> (Armas &amp; Combate),{" "}
                <strong>Bank_068</strong> (Sirenes), ou qualquer rádio em{" "}
                <strong>STREAMS</strong> para ouvir, visualizar a forma de onda e
                importar seus próprios áudios com conversão automática para o formato do
                GTA San Andreas.
              </p>
            </div>
          ) : (
            <div className="mx-auto w-full max-w-4xl space-y-4">
              {/* Item Metadata Header */}
              <div className="rounded-xl border border-zinc-800 bg-zinc-900/55 p-4">
                <div className="flex flex-wrap items-start justify-between gap-3">
                  <div>
                    <div className="flex flex-wrap items-center gap-1.5 font-mono text-[11px] text-zinc-400">
                      <span
                        className={`rounded px-1.5 py-0.5 font-bold ${
                          selected.kind === "sfx"
                            ? "bg-amber-500/20 text-amber-300"
                            : "bg-sky-500/20 text-sky-300"
                        }`}
                      >
                        {selected.kind === "sfx" ? "SFX" : "STREAM"}
                      </span>
                      <span>/</span>
                      <span className="text-zinc-200">{selected.archiveName}</span>
                      {selected.kind === "sfx" && (
                        <>
                          <span>/</span>
                          <span className="text-zinc-200">
                            {selected.bank.official_name}
                          </span>
                        </>
                      )}
                      <span>/</span>
                      <span className="font-bold text-amber-300">
                        {selected.kind === "sfx"
                          ? selected.sound.official_name
                          : selected.track.official_name}
                      </span>
                    </div>

                    <h2 className="mt-1.5 text-base font-bold text-zinc-100">
                      {selected.kind === "sfx"
                        ? selected.sound.community_name ??
                          selected.bank.community_name ??
                          `${selected.bank.official_name} / ${selected.sound.official_name}`
                        : selected.track.community_name ??
                          `${selected.archiveName} — ${selected.track.official_name}`}
                    </h2>

                    {selected.kind === "sfx" && selected.bank.community_name && (
                      <div className="mt-0.5 text-xs text-zinc-400">
                        Banco: <span className="text-zinc-200">{selected.bank.community_name}</span>
                      </div>
                    )}
                    {selected.archiveDesc && (
                      <div className="mt-0.5 text-xs text-zinc-500">
                        Biblioteca: {selected.archiveDesc}
                      </div>
                    )}
                  </div>

                  <button
                    onClick={handleExportSelected}
                    className="flex items-center gap-1.5 rounded-lg border border-zinc-700 bg-zinc-900 px-3 py-1.5 text-xs font-medium text-zinc-200 hover:bg-zinc-800"
                  >
                    <Download className="h-3.5 w-3.5 text-amber-400" />
                    Exportar {selected.kind === "sfx" ? "WAV" : "OGG"}
                  </button>
                </div>

                {/* Spec chips */}
                <div className="mt-3 flex flex-wrap gap-2 font-mono text-[11px]">
                  {selected.kind === "sfx" ? (
                    <>
                      <span className="rounded-md border border-zinc-800 bg-zinc-950 px-2 py-1 text-zinc-300">
                        Formato GTA: <strong className="text-amber-300">PCM 16-bit Mono</strong>
                      </span>
                      <span className="rounded-md border border-zinc-800 bg-zinc-950 px-2 py-1 text-zinc-300">
                        Taxa: <strong className="text-zinc-100">{selected.sound.sample_rate} Hz</strong>
                      </span>
                      <span className="rounded-md border border-zinc-800 bg-zinc-950 px-2 py-1 text-zinc-300">
                        Tamanho: <strong className="text-zinc-100">{formatBytes(selected.sound.byte_len)}</strong>
                      </span>
                      <span className="rounded-md border border-zinc-800 bg-zinc-950 px-2 py-1 text-zinc-300">
                        Loop:{" "}
                        <strong className="text-zinc-100">
                          {selected.sound.loop_offset >= 0
                            ? `Sim (sample ${selected.sound.loop_offset})`
                            : "Não (-1)"}
                        </strong>
                      </span>
                      {selected.sound.modloader_override_path && (
                        <span className="rounded-md border border-emerald-500/40 bg-emerald-500/15 px-2 py-1 text-emerald-300">
                          Ativo no ModLoader (gta-studio)
                        </span>
                      )}
                    </>
                  ) : (
                    <>
                      <span className="rounded-md border border-zinc-800 bg-zinc-950 px-2 py-1 text-zinc-300">
                        Formato GTA:{" "}
                        <strong className="text-sky-300">Ogg Vorbis Estéreo (XOR)</strong>
                      </span>
                      <span className="rounded-md border border-zinc-800 bg-zinc-950 px-2 py-1 text-zinc-300">
                        Tamanho OGG:{" "}
                        <strong className="text-zinc-100">
                          {formatBytes(selected.track.ogg_len)}
                        </strong>
                      </span>
                      {selected.track.modloader_override_path && (
                        <span className="rounded-md border border-emerald-500/40 bg-emerald-500/15 px-2 py-1 text-emerald-300">
                          Salvo no ModLoader (gta-studio)
                        </span>
                      )}
                    </>
                  )}
                </div>
              </div>

              {/* Audio Player & Waveform Visualizer */}
              <div className="rounded-xl border border-zinc-800 bg-zinc-900/55 p-4 space-y-3">
                <div className="flex items-center justify-between text-xs">
                  <div className="flex items-center gap-2 font-semibold text-zinc-200">
                    <Waves className="h-4 w-4 text-amber-400" />
                    Reprodutor &amp; Forma de Onda
                    <span
                      className={`rounded px-2 py-0.5 font-mono text-[10px] ${
                        playingSource === "converted"
                          ? "bg-emerald-500/20 text-emerald-300"
                          : "bg-amber-500/20 text-amber-300"
                      }`}
                    >
                      {playingSource === "converted"
                        ? "Preview: Novo Áudio Convertido"
                        : "Original do Jogo"}
                    </span>
                  </div>
                  <div className="font-mono text-[11px] text-zinc-400">
                    {formatDuration(currentTime)} / {formatDuration(duration)}
                  </div>
                </div>

                {/* Click-to-seek waveform canvas */}
                <div className="relative overflow-hidden rounded-lg border border-zinc-800 bg-zinc-950">
                  {loadingAudio && (
                    <div className="absolute inset-0 z-10 flex items-center justify-center bg-zinc-950/80 text-xs text-amber-300">
                      <Loader2 className="mr-2 h-4 w-4 animate-spin" />
                      Carregando áudio...
                    </div>
                  )}
                  <canvas
                    ref={waveformCanvasRef}
                    width={760}
                    height={96}
                    onClick={(e) => {
                      const el = audioElRef.current;
                      if (!el || !duration) return;
                      const rect = e.currentTarget.getBoundingClientRect();
                      const ratio = Math.max(
                        0,
                        Math.min(1, (e.clientX - rect.left) / rect.width),
                      );
                      el.currentTime = ratio * duration;
                      setCurrentTime(el.currentTime);
                    }}
                    className="h-24 w-full cursor-pointer"
                  />
                </div>

                {/* Transport controls */}
                <div className="flex flex-wrap items-center justify-between gap-3">
                  <div className="flex items-center gap-2">
                    <button
                      disabled={!audioUrl || loadingAudio}
                      onClick={() => {
                        const el = audioElRef.current;
                        if (!el) return;
                        if (el.paused) el.play().catch(() => {});
                        else el.pause();
                      }}
                      className="flex items-center gap-1.5 rounded-lg bg-amber-500 px-4 py-2 text-xs font-bold text-zinc-950 hover:bg-amber-400 disabled:opacity-40"
                    >
                      {isPlaying ? (
                        <Pause className="h-4 w-4" />
                      ) : (
                        <Play className="h-4 w-4" />
                      )}
                      {isPlaying ? "Pausar" : "Reproduzir"}
                    </button>

                    <button
                      disabled={!audioUrl}
                      onClick={() => {
                        const el = audioElRef.current;
                        if (!el) return;
                        el.pause();
                        el.currentTime = 0;
                        setCurrentTime(0);
                      }}
                      className="rounded-lg border border-zinc-700 bg-zinc-900 p-2 text-zinc-300 hover:bg-zinc-800 disabled:opacity-40"
                      title="Parar"
                    >
                      <Square className="h-3.5 w-3.5" />
                    </button>

                    <button
                      onClick={() => setLoopEnabled((v) => !v)}
                      title="Repetir em loop (ideal para testar motores e sirenes)"
                      className={`flex items-center gap-1 rounded-lg border px-2.5 py-2 text-xs font-medium ${
                        loopEnabled
                          ? "border-amber-500/40 bg-amber-500/15 text-amber-300"
                          : "border-zinc-700 bg-zinc-900 text-zinc-400 hover:text-zinc-200"
                      }`}
                    >
                      <Repeat className="h-3.5 w-3.5" />
                      Loop
                    </button>
                  </div>

                  <div className="flex items-center gap-2 text-xs text-zinc-400">
                    <Volume2 className="h-4 w-4" />
                    <input
                      type="range"
                      min={0}
                      max={1}
                      step={0.02}
                      value={volume}
                      onChange={(e) => {
                        const v = parseFloat(e.target.value);
                        setVolume(v);
                        if (audioElRef.current) audioElRef.current.volume = v;
                      }}
                      className="w-28 accent-amber-500"
                    />
                    <span className="w-8 font-mono text-[11px]">
                      {Math.round(volume * 100)}%
                    </span>
                  </div>
                </div>
              </div>

              {/* Universal Audio Importer & Automatic Format Converter */}
              <div className="rounded-xl border border-emerald-500/30 bg-emerald-950/15 p-4 space-y-3">
                <div className="flex flex-wrap items-start justify-between gap-2">
                  <div>
                    <h3 className="flex items-center gap-1.5 text-sm font-bold text-emerald-300">
                      <Upload className="h-4 w-4" />
                      Importar &amp; Converter Áudio Automaticamente para o Jogo
                    </h3>
                    <p className="mt-0.5 text-xs text-zinc-400">
                      Aceita <strong>MP3, WAV, OGG, FLAC, M4A, AAC, WMA, OPUS, AIFF</strong>{" "}
                      e converte automaticamente para o padrão exigido pelo GTA SA (
                      {selected.kind === "sfx"
                        ? "WAV PCM 16-bit Mono"
                        : "Ogg Vorbis Estéreo 44100 Hz"}
                      ).
                    </p>
                  </div>

                  {selected.kind === "sfx" && (
                    <div className="flex items-center gap-1.5 text-xs">
                      <span className="text-zinc-400">Taxa alvo:</span>
                      <select
                        value={targetRateMode}
                        onChange={(e) => setTargetRateMode(e.target.value)}
                        className="rounded-md border border-zinc-700 bg-zinc-950 px-2 py-1 font-mono text-xs text-zinc-100 outline-none focus:border-emerald-500"
                      >
                        <option value="original">
                          Original ({selected.sound.sample_rate} Hz — Recomendado)
                        </option>
                        <option value="source">Manter taxa do arquivo importado</option>
                        <option value="44100">44100 Hz</option>
                        <option value="32000">32000 Hz</option>
                        <option value="22050">22050 Hz</option>
                        <option value="16000">16000 Hz</option>
                        <option value="11025">11025 Hz</option>
                      </select>
                    </div>
                  )}
                </div>

                <div className="flex flex-wrap items-center gap-2">
                  <button
                    disabled={converting || applyingImport}
                    onClick={handlePickImportFile}
                    className="flex items-center gap-1.5 rounded-lg bg-emerald-500 px-4 py-2 text-xs font-bold text-zinc-950 hover:bg-emerald-400 disabled:opacity-40"
                  >
                    {converting ? (
                      <Loader2 className="h-4 w-4 animate-spin" />
                    ) : (
                      <Upload className="h-4 w-4" />
                    )}
                    {converting
                      ? "Convertendo áudio..."
                      : "Selecionar Arquivo de Áudio (Qualquer Formato)"}
                  </button>
                </div>

                {preparedImport && (
                  <div className="rounded-lg border border-emerald-500/40 bg-zinc-950/90 p-3 space-y-2.5">
                    <div className="flex flex-wrap items-center justify-between gap-2">
                      <div className="flex items-center gap-2 text-xs font-semibold text-emerald-300">
                        <CheckCircle2 className="h-4 w-4" />
                        Pronto para aplicar: <span className="font-mono text-zinc-100">{preparedImport.source_file_name}</span>
                      </div>
                      <div className="flex items-center gap-1.5 text-[11px]">
                        <button
                          onClick={() => handleSwitchPreview("original")}
                          className={`rounded border px-2 py-1 font-medium ${
                            playingSource === "original"
                              ? "border-amber-500/50 bg-amber-500/20 text-amber-200"
                              : "border-zinc-700 bg-zinc-900 text-zinc-300"
                          }`}
                        >
                          Ouvir Original
                        </button>
                        <button
                          onClick={() => handleSwitchPreview("converted")}
                          className={`rounded border px-2 py-1 font-medium ${
                            playingSource === "converted"
                              ? "border-emerald-500/50 bg-emerald-500/20 text-emerald-200"
                              : "border-zinc-700 bg-zinc-900 text-zinc-300"
                          }`}
                        >
                          Ouvir Convertido
                        </button>
                      </div>
                    </div>

                    <div className="flex flex-wrap gap-2 font-mono text-[10px] text-zinc-300">
                      <span className="rounded bg-zinc-900 px-2 py-0.5">
                        Saída: {preparedImport.target_format_label}
                      </span>
                      <span className="rounded bg-zinc-900 px-2 py-0.5">
                        Tamanho: {formatBytes(preparedImport.byte_len)}
                      </span>
                      <span className="rounded bg-zinc-900 px-2 py-0.5 text-zinc-400">
                        {preparedImport.converter_used}
                      </span>
                    </div>

                    {preparedImport.warnings.map((w, i) => (
                      <div
                        key={i}
                        className="flex items-start gap-1.5 rounded bg-amber-500/10 px-2.5 py-1.5 text-[11px] text-amber-200"
                      >
                        <AlertTriangle className="mt-0.5 h-3.5 w-3.5 shrink-0 text-amber-400" />
                        <span>{w}</span>
                      </div>
                    ))}

                    <div className="flex flex-wrap items-center gap-2 pt-1">
                      <button
                        disabled={applyingImport}
                        onClick={handleApplyToModLoader}
                        title="Recomendado: salva em modloader/gta-studio/audio/... sem alterar os arquivos originais do GTA"
                        className="flex items-center gap-1.5 rounded-lg bg-emerald-500 px-4 py-2 text-xs font-bold text-zinc-950 hover:bg-emerald-400 disabled:opacity-40"
                      >
                        <Package className="h-3.5 w-3.5" />
                        {applyingImport ? "Aplicando..." : "Salvar no ModLoader (Recomendado)"}
                      </button>

                      <button
                        disabled={applyingImport}
                        onClick={async () => { if (await confirmGameWrite("audio/SFX, audio/streams")) void handleApplyToGame(); }}
                        title="Grava diretamente em audio/SFX/ ou audio/streams/ e atualiza BankLkup.dat/TrakLkup.dat (cria backup .bak automático)"
                        className="flex items-center gap-1.5 rounded-lg border border-amber-500/40 bg-amber-500/15 px-4 py-2 text-xs font-semibold text-amber-200 hover:bg-amber-500 hover:text-zinc-950 disabled:opacity-40"
                      >
                        <Save className="h-3.5 w-3.5" />
                        {applyingImport ? "Gravando..." : "Salvar no jogo"}
                      </button>
                    </div>
                  </div>
                )}
              </div>
            </div>
          )}
        </main>
      </div>
    </div>
  );
}
