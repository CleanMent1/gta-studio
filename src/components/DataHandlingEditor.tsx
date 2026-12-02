import React, { useState, useEffect, useMemo, useCallback, useRef } from "react";
import { confirmGameWrite } from "../lib/gameWriteConfirm";
import * as THREE from "three";
import {
  Car,
  Search,
  Save,
  RotateCcw,
  Sparkles,
  Info,
  Weight,
  Gauge,
  Zap,
  Sliders,
  SlidersHorizontal,
  Navigation,
  CircleDot,
  Droplets,
  DollarSign,
  Shield,
  Lightbulb,
  MoveVertical,
  Flag,
  Flame,
  Bike as BikeIcon,
  Plane as PlaneIcon,
  Anchor as BoatIcon,
  RefreshCw,
  Check,
} from "lucide-react";
import {
  dataApi,
  HandlingFile,
  VehicleHandlingEntry,
} from "../api/dataApi";
import { regionApi } from "../api/regionApi";
import { buildDffSceneGraph } from "../utils/threeBuilders";
import type { GameCatalog } from "../types/catalog";
import type { ImgState } from "../types/img";
import {
  isometricThumbRenderer,
  adaptiveThumbBgClass,
  getCarColsData,
  type ThumbRenderOptions,
  type ThumbResult,
} from "../utils/isometricThumbRenderer";

interface DataHandlingEditorProps {
  catalog: GameCatalog | null;
  img?: ImgState | null;
  onNotify?: (message: string, type: "success" | "error" | "info") => void;
}

interface VehicleMiniThumbProps {
  vehicleName: string;
  canRender3D: boolean;
}

const VEH_THUMB_OPTS: ThumbRenderOptions = {
  angle: "ne",
  lightingMode: "studio",
  wireframe: false,
};

function VehicleMiniThumb({ vehicleName, canRender3D }: VehicleMiniThumbProps) {
  const wrapRef = useRef<HTMLDivElement | null>(null);
  const [inView, setInView] = useState(false);

  const key = isometricThumbRenderer.makeKey(vehicleName, vehicleName, VEH_THUMB_OPTS, 0);
  const cachedInit = canRender3D
    ? isometricThumbRenderer.getCachedResult(key) ?? null
    : null;
  const [thumb, setThumb] = useState<ThumbResult | null>(cachedInit);
  const [status, setStatus] = useState<"idle" | "loading" | "ready" | "missing">(
    cachedInit ? "ready" : "idle"
  );

  useEffect(() => {
    const el = wrapRef.current;
    if (!el) return;
    const observer = new IntersectionObserver(
      (entries) => {
        if (entries.some((e) => e.isIntersecting)) {
          setInView(true);
          observer.disconnect();
        }
      },
      { rootMargin: "200px" }
    );
    observer.observe(el);
    return () => observer.disconnect();
  }, []);

  useEffect(() => {
    if (!canRender3D) {
      setThumb(null);
      setStatus("idle");
      return;
    }
    const hit = isometricThumbRenderer.getCachedResult(key);
    if (hit) {
      setThumb(hit);
      setStatus("ready");
      return;
    }
    if (!inView) return;

    let cancelled = false;
    setStatus("loading");
    isometricThumbRenderer
      .requestThumbnailWithContrast(vehicleName, vehicleName, VEH_THUMB_OPTS, 0)
      .then((res) => {
        if (!cancelled) {
          setThumb(res);
          setStatus("ready");
        }
      })
      .catch(() => {
        if (!cancelled) setStatus("missing");
      });

    return () => {
      cancelled = true;
      isometricThumbRenderer.cancelQueued(key);
    };
  }, [canRender3D, inView, key, vehicleName]);

  const bgTone = thumb?.bgTone ?? "neutral";
  const bgClass = adaptiveThumbBgClass(bgTone);

  return (
    <div
      ref={wrapRef}
      className={`relative flex h-10 w-10 shrink-0 items-center justify-center overflow-hidden rounded-md border border-zinc-700/60 ${bgClass}`}
    >
      {status === "ready" && thumb ? (
        <img
          src={thumb.dataUrl}
          alt={vehicleName}
          className="h-full w-full object-contain pointer-events-none"
        />
      ) : (
        <Car className="h-5 w-5 text-zinc-600" />
      )}
    </div>
  );
}

// Parameter definition with rich explanatory tooltip
interface ParamMeta {
  key: keyof VehicleHandlingEntry;
  label: string;
  unit: string;
  icon: React.ComponentType<{ className?: string }>;
  min: number;
  max: number;
  step: number;
  desc: string;
  impact: string;
  safeRange: string;
}

// Tooltip field card component
function HandlingNumberField({
  meta,
  value,
  onChange,
}: {
  meta: ParamMeta;
  value: number;
  onChange: (val: number) => void;
}) {
  const [showTooltip, setShowTooltip] = useState(false);
  const Icon = meta.icon;

  return (
    <div className="relative rounded-lg border border-zinc-800 bg-zinc-900/60 p-2.5 transition hover:border-zinc-700">
      <div className="flex items-center justify-between gap-1.5 mb-1.5">
        <div className="flex items-center gap-1.5 min-w-0">
          <div className="flex h-5 w-5 shrink-0 items-center justify-center rounded bg-zinc-800 text-amber-400">
            <Icon className="h-3 w-3" />
          </div>
          <span className="truncate text-xs font-semibold text-zinc-200">
            {meta.label}
          </span>
          {meta.unit && (
            <span className="text-[10px] text-zinc-500">({meta.unit})</span>
          )}
        </div>

        {/* Info Tooltip Hover Badge */}
        <div className="relative">
          <button
            type="button"
            onMouseEnter={() => setShowTooltip(true)}
            onMouseLeave={() => setShowTooltip(false)}
            onClick={() => setShowTooltip((p) => !p)}
            className="flex h-4 w-4 items-center justify-center rounded-full text-zinc-400 hover:bg-zinc-800 hover:text-amber-300 transition"
          >
            <Info className="h-3.5 w-3.5" />
          </button>

          {showTooltip && (
            <div className="absolute right-0 top-6 z-50 w-72 rounded-lg border border-amber-500/30 bg-zinc-900 p-3 shadow-2xl text-xs space-y-1.5 text-zinc-300 pointer-events-none">
              <div className="font-bold text-amber-300 flex items-center gap-1">
                <Info className="h-3.5 w-3.5" />
                {meta.label}
              </div>
              <p className="text-[11px] leading-relaxed text-zinc-300">{meta.desc}</p>
              <div className="border-t border-zinc-800 pt-1.5 text-[10px]">
                <span className="font-semibold text-amber-400">Impacto no Jogo: </span>
                <span className="text-zinc-400">{meta.impact}</span>
              </div>
              <div className="text-[10px] text-zinc-400">
                <span className="font-semibold text-zinc-300">Faixa Segura: </span>
                {meta.safeRange}
              </div>
            </div>
          )}
        </div>
      </div>

      <div className="flex items-center gap-2">
        <input
          type="range"
          min={meta.min}
          max={meta.max}
          step={meta.step}
          value={isNaN(value) ? meta.min : value}
          onChange={(e) => onChange(parseFloat(e.target.value) || 0)}
          className="h-1.5 flex-1 cursor-pointer appearance-none rounded-lg bg-zinc-800 accent-amber-500"
        />
        <input
          type="number"
          min={meta.min}
          max={meta.max}
          step={meta.step}
          value={isNaN(value) ? 0 : value}
          onChange={(e) => onChange(parseFloat(e.target.value) || 0)}
          className="w-20 rounded border border-zinc-700 bg-zinc-950 px-2 py-0.5 text-right font-mono text-xs text-zinc-100 outline-none focus:border-amber-500"
        />
      </div>
    </div>
  );
}

// Model flags definitions
interface FlagDef {
  bit: number;
  name: string;
  label: string;
  desc: string;
}

const MODEL_FLAGS_DEFS: FlagDef[] = [
  // Digit 1 (bits 0-3)
  { bit: 0, name: "IS_VAN", label: "Portas Traseiras de Van", desc: "Permite animação de portas traseiras duplas." },
  { bit: 1, name: "IS_BUS", label: "Comportamento de Ônibus", desc: "Para em pontos de ônibus e tenta pegar passageiros." },
  { bit: 2, name: "IS_LOW", label: "Piloto Rebaixado / Low", desc: "Piloto e passageiros sentam rebaixados e inclinados para trás." },
  { bit: 3, name: "IS_BIG", label: "Veículo Grande (IA Curvas)", desc: "Faz a IA abrir curvas largas para veículos compridos/grandes." },
  // Digit 2 (bits 4-7)
  { bit: 4, name: "REVERSE_BONNET", label: "Capô Invertido", desc: "O capô dianteiro abre no sentido inverso (para frente)." },
  { bit: 5, name: "HANGING_BOOT", label: "Porta-malas Suspenso", desc: "Abre para cima em ângulo elevado." },
  { bit: 6, name: "TAILGATE_BOOT", label: "Tampa de Caçamba / Picape", desc: "Abre para baixo como caçamba de picape." },
  { bit: 7, name: "NOSWING_BOOT", label: "Porta-malas Fixo", desc: "Não balança nas curvas ao abrir." },
  // Digit 3 (bits 8-11)
  { bit: 8, name: "NO_DOORS", label: "Sem Portas", desc: "CJ entra direto sem tocar em maçanetas ou abrir portas." },
  { bit: 9, name: "TANDEM_SEATS", label: "Assentos em Fila (Motos)", desc: "Passageiro senta atrás do motorista no mesmo eixo." },
  { bit: 10, name: "SIT_IN_BOAT", label: "Animação Sentada em Barco", desc: "Posiciona o piloto sentado no interior da embarcação." },
  { bit: 11, name: "CONVERTIBLE", label: "Conversível / Sem Teto", desc: "Teto aberto; pedestres e CJ visíveis por cima." },
  // Digit 4 (bits 12-15)
  { bit: 12, name: "NO_EXHAUST", label: "Sem Escapamento", desc: "Não solta fumaça de escapamento." },
  { bit: 13, name: "DOUBLE_EXHAUST", label: "Escapamento Duplo", desc: "Emite fumaça e fogo de nitro em ambos os lados do escapamento." },
  { bit: 14, name: "NO1FPS_LOOK_BEHIND", label: "Sem 1ª Pessoa Atrás", desc: "Desativa câmera interna ao olhar para trás." },
  { bit: 15, name: "FORCE_DOOR_CHECK", label: "Forçar Trava de Portas", desc: "Força verificação de integridade física das portas." },
  // Digit 5 (bits 16-19)
  { bit: 16, name: "AXLE_F_NOTILT", label: "Eixo Frontal Fixo", desc: "Eixo dianteiro não se inclina lateralmente." },
  { bit: 17, name: "AXLE_F_SOLID", label: "Eixo Rígido Frontal", desc: "Suspensão de eixo rígido na dianteira." },
  { bit: 18, name: "AXLE_F_MCPHERSON", label: "Suspensão McPherson Frontal", desc: "Tipo de suspensão independente McPherson dianteira." },
  { bit: 19, name: "AXLE_F_REVERSE", label: "Eixo Frontal Reverso", desc: "Braço de suspensão dianteiro invertido." },
  // Digit 6 (bits 20-23)
  { bit: 20, name: "AXLE_R_NOTILT", label: "Eixo Traseiro Fixo", desc: "Eixo traseiro não se inclina lateralmente." },
  { bit: 21, name: "AXLE_R_SOLID", label: "Eixo Rígido Traseiro", desc: "Suspensão de eixo rígido na traseira." },
  { bit: 22, name: "AXLE_R_MCPHERSON", label: "Suspensão McPherson Traseira", desc: "Tipo de suspensão independente traseira." },
  { bit: 23, name: "AXLE_R_REVERSE", label: "Eixo Traseiro Reverso", desc: "Braço de suspensão traseiro invertido." },
  // Digit 7 (bits 24-27)
  { bit: 24, name: "IS_BIKE", label: "Classificar como Moto", desc: "Ativa física de motocicletas e inclinação corporal." },
  { bit: 25, name: "IS_HELI", label: "Classificar como Helicóptero", desc: "Ativa rotores, pás e física de helicópteros." },
  { bit: 26, name: "IS_PLANE", label: "Classificar como Avião", desc: "Ativa asas, sustentação de voo e superfícies de controle." },
  { bit: 27, name: "IS_BOAT", label: "Classificar como Barco", desc: "Ativa flutuabilidade náutica e física aquática." },
  // Digit 8 (bits 28-31)
  { bit: 28, name: "BOUNCE_PANELS", label: "Painéis Elásticos", desc: "Painéis de lataria rebatem ligeiramente ao bater." },
  { bit: 29, name: "DOUBLE_RWHEELS", label: "Pneus Traseiros Duplos", desc: "Gera rodagem dupla nas rodas traseiras (caminhões e carretas)." },
  { bit: 30, name: "FORCE_GROUND_CLEARANCE", label: "Vão Livre Forçado", desc: "Mantém altura livre do solo forçada." },
  { bit: 31, name: "IS_HATCHBACK", label: "Carroceria Hatchback", desc: "Classifica porta-malas traseiro estilo hatchback." },
];

const HANDLING_FLAGS_DEFS: FlagDef[] = [
  // Digit 1 (bits 0-3)
  { bit: 0, name: "1G_BOOST", label: "Turbo 1ª Marcha", desc: "Arrancada brutal com aumento de aceleração na 1ª marcha." },
  { bit: 1, name: "2G_BOOST", label: "Turbo 2ª Marcha", desc: "Potência extra mantida durante a 2ª marcha." },
  { bit: 2, name: "NPC_ANTI_ROLL", label: "Anti-Capotamento NPC", desc: "Impede pedestres/NPCs de capotarem o veículo facilmente." },
  { bit: 3, name: "NPC_NEUTRAL_HANDL", label: "Dirigibilidade Neutra NPC", desc: "Força comportamento de condução neutro para a IA." },
  // Digit 2 (bits 4-7)
  { bit: 4, name: "NO_HANDBRAKE", label: "Sem Freio de Mão", desc: "Desativa o botão de freio de mão (rodas não travam)." },
  { bit: 5, name: "STEER_REARWHEELS", label: "Esterçamento Traseiro", desc: "As rodas traseiras esterçam junto ao virar." },
  { bit: 6, name: "HB_REARWHEEL_STEER", label: "Esterço no Freio de Mão", desc: "Puxar o freio de mão ativa esterçamento traseiro." },
  { bit: 7, name: "ALT_STEER_OPT", label: "Direção Alternativa", desc: "Ativa perfil de direção alternativo." },
  // Digit 3 (bits 8-11)
  { bit: 8, name: "WHEEL_F_NARROW2", label: "Roda Frontal Ultra Fina", desc: "Afinamento severo das rodas dianteiras." },
  { bit: 9, name: "WHEEL_F_NARROW", label: "Roda Frontal Fina", desc: "Rodas dianteiras mais estreitas que o padrão." },
  { bit: 10, name: "WHEEL_F_WIDE", label: "Roda Frontal Larga", desc: "Rodas dianteiras mais largas com visual esportivo." },
  { bit: 11, name: "WHEEL_F_WIDE2", label: "Roda Frontal Ultra Larga", desc: "Pneus dianteiros super largos." },
  // Digit 4 (bits 12-15)
  { bit: 12, name: "WHEEL_R_NARROW2", label: "Roda Traseira Ultra Fina", desc: "Afinamento severo das rodas traseiras." },
  { bit: 13, name: "WHEEL_R_NARROW", label: "Roda Traseira Fina", desc: "Rodas traseiras mais estreitas que o padrão." },
  { bit: 14, name: "WHEEL_R_WIDE", label: "Roda Traseira Larga", desc: "Rodas traseiras mais largas com visual esportivo." },
  { bit: 15, name: "WHEEL_R_WIDE2", label: "Roda Traseira Ultra Larga", desc: "Pneus traseiros super largos (estilo dragster)." },
  // Digit 5 (bits 16-19)
  { bit: 16, name: "HYDRAULIC_GEOM", label: "Geometria Hidráulica", desc: "Permite instalação e funcionamento correto de suspensão hidráulica." },
  { bit: 17, name: "HYDRAULIC_INST", label: "Hidráulica de Fábrica", desc: "O veículo já sai spawnado com suspensão hidráulica instalada." },
  { bit: 18, name: "HYDRAULIC_NONE", label: "Proibir Hidráulica", desc: "Impede instalação de suspensão hidráulica nas oficinas." },
  { bit: 19, name: "NOS_INST", label: "Nitro de Fábrica", desc: "O veículo já nasce equipado com Nitro (N2O)." },
  // Digit 6 (bits 20-23)
  { bit: 20, name: "OFFROAD_ABILITY", label: "Aptidão Off-Road Leve", desc: "Mantém tração e aderência ao dirigir na terra, grama ou areia." },
  { bit: 21, name: "OFFROAD_ABILITY2", label: "Aptidão Off-Road Pesada", desc: "Excelente tração em subidas íngremes e lamaçal." },
  { bit: 22, name: "HALOGEN_LIGHTS", label: "Faróis de Halogênio / Xênon", desc: "Faróis brancos brilhantes em vez da lâmpada amarela tradicional." },
  { bit: 23, name: "PROC_REARWHEEL_1ST", label: "Processar Traseira 1º", desc: "Física calcula a suspensão traseira antes da dianteira." },
  // Digit 7 (bits 24-27)
  { bit: 24, name: "USE_MAXSP_LIMIT", label: "Limitador de Velocidade", desc: "Impede o veículo de ultrapassar rigidamente o limite fMaxVelocity." },
  { bit: 25, name: "LOW_RIDER", label: "Tuning Lowrider (Loco Low)", desc: "Permite tunar nas oficinas Loco Low Co." },
  { bit: 26, name: "STREET_RACER", label: "Tuning Street Racer (WAA)", desc: "Permite tunar na oficina Wheel Arch Angels." },
  // Digit 8 (bits 28-31)
  { bit: 27, name: "SWINGING_CHASSIS", label: "Chassi com Balanço de Inércia", desc: "O chassi balança bastante com as forças G em curvas." },
];

export function DataHandlingEditor({ catalog, img: _img, onNotify }: DataHandlingEditorProps) {
  const [fileData, setFileData] = useState<HandlingFile | null>(null);
  const [initialData, setInitialData] = useState<HandlingFile | null>(null);
  const [loading, setLoading] = useState(true);
  const [savingDirect, setSavingDirect] = useState(false);
  const [savingModLoader, setSavingModLoader] = useState(false);

  // Search & Filter
  const [search, setSearch] = useState("");
  const [typeFilter, setTypeFilter] = useState<"all" | "cars" | "bikes" | "flying" | "boats">("all");
  const [selectedVehId, setSelectedVehId] = useState<string>("INFERNUS");

  // Tab
  const [activeTab, setActiveTab] = useState<
    "geral" | "tracao" | "motor" | "freios" | "suspensao" | "danos" | "mflags" | "hflags" | "especial"
  >("geral");

  // 3D Canvas Preview
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const [sceneLoading, setSceneLoading] = useState(false);

  // Load handling.cfg
  const loadData = useCallback(async () => {
    setLoading(true);
    try {
      const res = await dataApi.loadHandling(true);
      setFileData(res);
      setInitialData(JSON.parse(JSON.stringify(res)));
      if (res.vehicles.length > 0 && !res.vehicles.some((v) => v.vehicle_identifier === selectedVehId)) {
        setSelectedVehId(res.vehicles[0]?.vehicle_identifier ?? "INFERNUS");
      }
    } catch (e) {
      onNotify?.(`Erro ao carregar handling.cfg: ${e}`, "error");
    } finally {
      setLoading(false);
    }
  }, [selectedVehId, onNotify]);

  useEffect(() => {
    loadData();
  }, [loadData]);

  // Selected vehicle handling entry
  const activeVeh = useMemo(() => {
    if (!fileData) return null;
    return fileData.vehicles.find((v) => v.vehicle_identifier === selectedVehId) ?? fileData.vehicles[0] ?? null;
  }, [fileData, selectedVehId]);

  // Special data entries for active vehicle
  const activeBike = useMemo(() => {
    if (!fileData || !activeVeh) return null;
    return fileData.bikes.find((b) => b.vehicle_identifier === activeVeh.vehicle_identifier) ?? null;
  }, [fileData, activeVeh]);

  const activeFlying = useMemo(() => {
    if (!fileData || !activeVeh) return null;
    return fileData.flying.find((f) => f.vehicle_identifier === activeVeh.vehicle_identifier) ?? null;
  }, [fileData, activeVeh]);

  const activeBoat = useMemo(() => {
    if (!fileData || !activeVeh) return null;
    return fileData.boats.find((b) => b.vehicle_identifier === activeVeh.vehicle_identifier) ?? null;
  }, [fileData, activeVeh]);

  const hasSpecialData = Boolean(activeBike || activeFlying || activeBoat);

  // Filtered vehicles list
  const filteredVehicles = useMemo(() => {
    if (!fileData) return [];
    return fileData.vehicles.filter((v) => {
      const id = v.vehicle_identifier.toLowerCase();
      if (search && !id.includes(search.toLowerCase())) return false;

      if (typeFilter === "bikes") {
        return fileData.bikes.some((b) => b.vehicle_identifier === v.vehicle_identifier);
      }
      if (typeFilter === "flying") {
        return fileData.flying.some((f) => f.vehicle_identifier === v.vehicle_identifier);
      }
      if (typeFilter === "boats") {
        return fileData.boats.some((b) => b.vehicle_identifier === v.vehicle_identifier);
      }
      if (typeFilter === "cars") {
        const isB = fileData.bikes.some((b) => b.vehicle_identifier === v.vehicle_identifier);
        const isF = fileData.flying.some((f) => f.vehicle_identifier === v.vehicle_identifier);
        const isBoat = fileData.boats.some((b) => b.vehicle_identifier === v.vehicle_identifier);
        return !isB && !isF && !isBoat;
      }
      return true;
    });
  }, [fileData, search, typeFilter]);

  // Update a single field on the active vehicle
  const updateField = useCallback(
    <K extends keyof VehicleHandlingEntry>(key: K, value: VehicleHandlingEntry[K]) => {
      if (!activeVeh) return;
      setFileData((prev) => {
        if (!prev) return null;
        const newVehicles = prev.vehicles.map((v) => {
          if (v.vehicle_identifier !== activeVeh.vehicle_identifier) return v;
          return { ...v, [key]: value };
        });
        return { ...prev, vehicles: newVehicles };
      });
    },
    [activeVeh]
  );

  // Bitmask toggle for model_flags or handling_flags
  const toggleFlag = useCallback(
    (kind: "model_flags" | "handling_flags", bit: number) => {
      if (!activeVeh) return;
      const currentHex = activeVeh[kind];
      const currentVal = parseInt(currentHex, 16) || 0;
      const mask = 1 << bit;
      const newVal = (currentVal ^ mask) >>> 0;
      const newHex = newVal.toString(16).toUpperCase();
      updateField(kind, newHex);
    },
    [activeVeh, updateField]
  );

  const activeVehIdentifier = activeVeh?.vehicle_identifier ?? null;

  // 3D Scene setup
  useEffect(() => {
    if (!canvasRef.current || !activeVehIdentifier) return;
    const canvas = canvasRef.current;
    const width = canvas.clientWidth || 320;
    const height = canvas.clientHeight || 200;

    const renderer = new THREE.WebGLRenderer({ canvas, antialias: true, alpha: true });
    renderer.setSize(width, height);
    renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
    renderer.outputColorSpace = THREE.SRGBColorSpace;

    const scene = new THREE.Scene();
    scene.background = new THREE.Color(0x121214);

    const camera = new THREE.PerspectiveCamera(40, width / height, 0.1, 100);

    const ambient = new THREE.AmbientLight(0xffffff, 0.95);
    scene.add(ambient);

    const dirLight1 = new THREE.DirectionalLight(0xffffff, 1.35);
    dirLight1.position.set(5, 10, 7);
    scene.add(dirLight1);

    const dirLight2 = new THREE.DirectionalLight(0x90b0e0, 0.65);
    dirLight2.position.set(-5, 4, -5);
    scene.add(dirLight2);

    const grid = new THREE.GridHelper(8, 16, 0x3f3f46, 0x27272a);
    grid.position.y = -0.01;
    scene.add(grid);

    const gtaRoot = new THREE.Group();
    gtaRoot.rotation.x = -Math.PI / 2; // GTA Z-up -> Three.js Y-up
    scene.add(gtaRoot);

    let isMouseDown = false;
    let prevMouseX = 0;
    let prevMouseY = 0;
    let lookAtY = 0.6;
    const spherical = { radius: 5.5, theta: -Math.PI * 0.75, phi: Math.PI / 3 };

    const updateCameraPos = () => {
      camera.position.x = spherical.radius * Math.sin(spherical.phi) * Math.sin(spherical.theta);
      camera.position.y = lookAtY + spherical.radius * Math.cos(spherical.phi);
      camera.position.z = spherical.radius * Math.sin(spherical.phi) * Math.cos(spherical.theta);
      camera.lookAt(0, lookAtY, 0);
    };
    updateCameraPos();

    const onMouseDown = (e: MouseEvent) => {
      isMouseDown = true;
      prevMouseX = e.clientX;
      prevMouseY = e.clientY;
    };
    const onMouseMove = (e: MouseEvent) => {
      if (!isMouseDown) return;
      const dx = e.clientX - prevMouseX;
      const dy = e.clientY - prevMouseY;
      prevMouseX = e.clientX;
      prevMouseY = e.clientY;

      spherical.theta -= dx * 0.01;
      spherical.phi = Math.max(0.1, Math.min(Math.PI / 2 - 0.05, spherical.phi - dy * 0.01));
      updateCameraPos();
    };
    const onMouseUp = () => {
      isMouseDown = false;
    };
    const onWheel = (e: WheelEvent) => {
      e.preventDefault();
      spherical.radius = Math.max(1.8, Math.min(18, spherical.radius + e.deltaY * 0.005));
      updateCameraPos();
    };

    canvas.addEventListener("mousedown", onMouseDown);
    window.addEventListener("mousemove", onMouseMove);
    window.addEventListener("mouseup", onMouseUp);
    canvas.addEventListener("wheel", onWheel, { passive: false });

    // Load actual DFF
    let activeModelNode: THREE.Group | null = null;
    let activeDisposables: Array<{ dispose: () => void }> = [];
    let cancelled = false;
    setSceneLoading(true);

    const vehName = activeVehIdentifier.toLowerCase();
    Promise.all([regionApi.getModelPreview(vehName, vehName), getCarColsData()])
      .then(([bundle, carCols]) => {
        if (cancelled || !bundle?.clump) {
          setSceneLoading(false);
          return;
        }

        const carEntry = carCols?.cars.find(
          (c) => c.vehicle_name.toLowerCase() === vehName,
        );
        let vehicleColors:
          | {
              color1?: [number, number, number];
              color2?: [number, number, number];
              color3?: [number, number, number];
              color4?: [number, number, number];
            }
          | undefined;
        if (carEntry && carCols && carEntry.variations.length > 0) {
          const colorMap = new Map(carCols.colors.map((c) => [c.id, c]));
          const firstVar = carEntry.variations[0];
          const c1 = firstVar?.colors[0] !== undefined ? colorMap.get(firstVar.colors[0]) : undefined;
          const c2 = firstVar?.colors[1] !== undefined ? colorMap.get(firstVar.colors[1]) : undefined;
          const c3 = firstVar?.colors[2] !== undefined ? colorMap.get(firstVar.colors[2]) : undefined;
          const c4 = firstVar?.colors[3] !== undefined ? colorMap.get(firstVar.colors[3]) : undefined;
          vehicleColors = {
            color1: c1 ? [c1.r, c1.g, c1.b] : undefined,
            color2: c2 ? [c2.r, c2.g, c2.b] : undefined,
            color3: c3 ? [c3.r, c3.g, c3.b] : undefined,
            color4: c4 ? [c4.r, c4.g, c4.b] : undefined,
          };
        }

        const hiddenAtomics = new Set<number>();
        for (const a of bundle.clump.atomics) {
          const fname = (bundle.clump.frames[a.frame_index]?.name ?? "").toLowerCase();
          if (fname.includes("_dam") || fname.includes("_vlo")) {
            hiddenAtomics.add(a.index);
          }
        }

        const built = buildDffSceneGraph(bundle.clump, bundle.textures, {
          lightingMode: "studio",
          nightBlend: 0.88,
          wireframe: false,
          backfaceCulling: false,
          show2dfx: false,
          hiddenAtomics,
          vehicleColors,
        });

        if (cancelled) {
          for (const d of built.disposables) d.dispose();
          return;
        }
        activeModelNode = built.root;
        activeDisposables = built.disposables;

        // Center locally, mount in GTA Z-up -> Three.js Y-up root, then rest tires cleanly on y = 0
        built.root.position.set(0, 0, 0);
        built.root.updateMatrixWorld(true);
        const localBox = new THREE.Box3().setFromObject(built.root);
        if (!localBox.isEmpty()) {
          const localCenter = localBox.getCenter(new THREE.Vector3());
          built.root.position.sub(localCenter);
        }
        gtaRoot.add(built.root);

        gtaRoot.updateMatrixWorld(true);
        const worldBox = new THREE.Box3().setFromObject(gtaRoot);
        if (!worldBox.isEmpty()) {
          gtaRoot.position.y = -worldBox.min.y;
          const size = worldBox.getSize(new THREE.Vector3());
          lookAtY = size.y * 0.45;
          spherical.radius = Math.max(size.length() * 1.15, 3.8);
          updateCameraPos();
        }
        setSceneLoading(false);
      })
      .catch(() => {
        if (!cancelled) setSceneLoading(false);
      });

    let animId = 0;
    const animate = () => {
      animId = requestAnimationFrame(animate);
      renderer.render(scene, camera);
    };
    animate();

    return () => {
      cancelAnimationFrame(animId);
      cancelled = true;
      canvas.removeEventListener("mousedown", onMouseDown);
      window.removeEventListener("mousemove", onMouseMove);
      window.removeEventListener("mouseup", onMouseUp);
      canvas.removeEventListener("wheel", onWheel);
      if (activeModelNode) gtaRoot.remove(activeModelNode);
      for (const d of activeDisposables) {
        try {
          d.dispose();
        } catch {}
      }
      renderer.dispose();
    };
  }, [activeVehIdentifier]);

  // Undo changes
  const handleUndo = useCallback(() => {
    if (!initialData) return;
    setFileData(JSON.parse(JSON.stringify(initialData)));
    onNotify?.("Alterações revertidas para o estado original carregado.", "info");
  }, [initialData, onNotify]);

  // Save to ModLoader
  const handleSaveModLoader = useCallback(async () => {
    if (!fileData) return;
    setSavingModLoader(true);
    try {
      const res = await dataApi.saveHandlingModLoader(fileData);
      onNotify?.(res.summary, "success");
      setInitialData(JSON.parse(JSON.stringify(fileData)));
    } catch (e) {
      onNotify?.(`Falha ao salvar no ModLoader: ${e}`, "error");
    } finally {
      setSavingModLoader(false);
    }
  }, [fileData, onNotify]);

  // Save Direct to data/handling.cfg with .bak backup
  const handleSaveDirect = useCallback(async () => {
    if (!fileData) return;
    if (!(await confirmGameWrite("data/handling.cfg"))) return;
    setSavingDirect(true);
    try {
      const res = await dataApi.saveHandlingDirect(fileData);
      onNotify?.(res, "success");
      setInitialData(JSON.parse(JSON.stringify(fileData)));
    } catch (e) {
      onNotify?.(`Falha ao salvar no jogo: ${e}`, "error");
    } finally {
      setSavingDirect(false);
    }
  }, [fileData, onNotify]);

  if (loading) {
    return (
      <div className="flex flex-1 items-center justify-center bg-zinc-950 p-6 text-zinc-400">
        <RefreshCw className="mr-2 h-5 w-5 animate-spin text-amber-500" />
        Carregando física do handling.cfg...
      </div>
    );
  }

  if (!fileData || !activeVeh) {
    return (
      <div className="flex flex-1 items-center justify-center bg-zinc-950 p-6 text-zinc-400">
        Nenhum registro encontrado no handling.cfg.
      </div>
    );
  }

  const modelFlagsVal = parseInt(activeVeh.model_flags, 16) || 0;
  const handlingFlagsVal = parseInt(activeVeh.handling_flags, 16) || 0;

  return (
    <div className="flex flex-1 overflow-hidden bg-zinc-950 text-zinc-100">
      {/* Sidebar: Vehicle List */}
      <aside className="flex w-64 shrink-0 flex-col border-r border-zinc-800 bg-zinc-900/40">
        <div className="p-2.5 border-b border-zinc-800 space-y-2">
          <div className="flex items-center justify-between">
            <span className="text-xs font-bold text-zinc-200 flex items-center gap-1.5">
              <SlidersHorizontal className="h-4 w-4 text-amber-400" />
              handling.cfg
            </span>
            <span className="text-[10px] text-zinc-500">
              {filteredVehicles.length} veículos
            </span>
          </div>

          <div className="relative">
            <Search className="pointer-events-none absolute left-2 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-zinc-500" />
            <input
              type="text"
              placeholder="Buscar veículo (ex: INFERNUS)..."
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              className="w-full rounded border border-zinc-800 bg-zinc-950 py-1 pl-7 pr-2 text-xs text-zinc-200 placeholder-zinc-500 outline-none focus:border-amber-500"
            />
          </div>

          {/* Type Filter Pills */}
          <div className="flex items-center gap-1 text-[10px] overflow-x-auto pb-0.5">
            {[
              { id: "all", label: "Todos" },
              { id: "cars", label: "Carros" },
              { id: "bikes", label: "Motos" },
              { id: "flying", label: "Aéreos" },
              { id: "boats", label: "Barcos" },
            ].map((tab) => (
              <button
                key={tab.id}
                onClick={() => setTypeFilter(tab.id as any)}
                className={`rounded px-1.5 py-0.5 font-semibold transition shrink-0 ${
                  typeFilter === tab.id
                    ? "bg-amber-500 text-zinc-950"
                    : "bg-zinc-800 text-zinc-400 hover:text-zinc-200"
                }`}
              >
                {tab.label}
              </button>
            ))}
          </div>
        </div>

        {/* Vehicles list */}
        <div className="min-h-0 flex-1 overflow-y-auto p-1.5 space-y-1">
          {filteredVehicles.map((v) => {
            const isSelected = v.vehicle_identifier === activeVeh.vehicle_identifier;
            const isB = fileData.bikes.some((b) => b.vehicle_identifier === v.vehicle_identifier);
            const isF = fileData.flying.some((f) => f.vehicle_identifier === v.vehicle_identifier);
            const isBoat = fileData.boats.some((b) => b.vehicle_identifier === v.vehicle_identifier);

            return (
              <button
                key={v.vehicle_identifier}
                onClick={() => setSelectedVehId(v.vehicle_identifier)}
                className={`flex w-full items-center gap-2 rounded-lg p-1.5 text-left transition ${
                  isSelected
                    ? "bg-amber-500/15 border border-amber-500/50 text-amber-200"
                    : "hover:bg-zinc-800/60 border border-transparent text-zinc-300"
                }`}
              >
                <VehicleMiniThumb vehicleName={v.vehicle_identifier} canRender3D={Boolean(catalog)} />
                <div className="min-w-0 flex-1">
                  <div className="flex items-center justify-between gap-1">
                    <span className="truncate font-mono text-xs font-bold text-zinc-100">
                      {v.vehicle_identifier}
                    </span>
                    {isB ? (
                      <span title="Moto"><BikeIcon className="h-3 w-3 text-emerald-400 shrink-0" /></span>
                    ) : isF ? (
                      <span title="Aeronave"><PlaneIcon className="h-3 w-3 text-sky-400 shrink-0" /></span>
                    ) : isBoat ? (
                      <span title="Barco"><BoatIcon className="h-3 w-3 text-cyan-400 shrink-0" /></span>
                    ) : (
                      <span title="Carro"><Car className="h-3 w-3 text-zinc-500 shrink-0" /></span>
                    )}
                  </div>
                  <div className="flex items-center gap-2 text-[10px] text-zinc-400 mt-0.5">
                    <span>{v.transmission_max_velocity} km/h</span>
                    <span>•</span>
                    <span>{v.f_mass} kg</span>
                    <span>•</span>
                    <span className="font-semibold text-zinc-300">
                      {v.transmission_drive_type === "4" ? "4x4" : `${v.transmission_drive_type}WD`}
                    </span>
                  </div>
                </div>
              </button>
            );
          })}
        </div>
      </aside>

      {/* Main Content Area */}
      <div className="flex min-w-0 flex-1 flex-col overflow-hidden">
        {/* Top Header Actions */}
        <header className="flex items-center justify-between border-b border-zinc-800 bg-zinc-900/70 px-4 py-2.5">
          <div className="flex items-center gap-3">
            <div className="flex h-9 w-9 items-center justify-center rounded-lg bg-amber-500/20 text-amber-400 border border-amber-500/40">
              <Gauge className="h-5 w-5" />
            </div>
            <div>
              <div className="flex items-center gap-2">
                <h1 className="font-mono text-base font-bold text-zinc-100">
                  {activeVeh.vehicle_identifier}
                </h1>
                {fileData.loaded_from_modloader && (
                  <span className="rounded bg-emerald-500/20 px-1.5 py-0.5 text-[9px] font-bold text-emerald-300 border border-emerald-500/30">
                    ModLoader
                  </span>
                )}
                <span className="text-xs text-zinc-400">
                  {activeVeh.transmission_max_velocity} Km/h · {activeVeh.f_mass} Kg · {activeVeh.n_monetary_value} $
                </span>
              </div>
              <p className="text-[11px] text-zinc-400">
                Passe o mouse sobre os ícones de informação <Info className="inline h-3 w-3 text-amber-400" /> para ver a explicação e impacto prático de cada física no jogo.
              </p>
            </div>
          </div>

          <div className="flex items-center gap-2">
            <button
              onClick={handleUndo}
              title="Desfazer alterações e recarregar arquivo original"
              className="flex items-center gap-1.5 rounded-lg border border-zinc-700 bg-zinc-800/80 px-2.5 py-1.5 text-xs font-semibold text-zinc-300 hover:bg-zinc-700 transition"
            >
              <RotateCcw className="h-3.5 w-3.5" />
              Desfazer
            </button>

            <button
              onClick={handleSaveModLoader}
              disabled={savingModLoader}
              className="flex items-center gap-1.5 rounded-lg border border-emerald-500/40 bg-emerald-500/20 px-3 py-1.5 text-xs font-bold text-emerald-300 hover:bg-emerald-500/30 transition disabled:opacity-50"
            >
              <Sparkles className="h-3.5 w-3.5" />
              {savingModLoader ? "Salvando..." : "Salvar no ModLoader"}
            </button>

            <button
              onClick={handleSaveDirect}
              disabled={savingDirect}
              className="flex items-center gap-1.5 rounded-lg bg-amber-500 px-3 py-1.5 text-xs font-bold text-zinc-950 hover:bg-amber-400 transition disabled:opacity-50"
            >
              <Save className="h-3.5 w-3.5" />
              {savingDirect ? "Salvando..." : "Salvar no jogo"}
            </button>
          </div>
        </header>

        {/* 3D WebGL Vehicle Preview + Quick Specs Header */}
        <div className="flex border-b border-zinc-800 bg-zinc-950/80 p-3 gap-3">
          <div className="relative h-44 w-72 shrink-0 rounded-lg border border-zinc-800 overflow-hidden bg-zinc-900 shadow-inner">
            <canvas ref={canvasRef} className="h-full w-full cursor-grab active:cursor-grabbing" />
            {sceneLoading && (
              <div className="absolute inset-0 flex items-center justify-center bg-zinc-950/70 text-xs text-amber-400">
                <RefreshCw className="mr-1.5 h-3.5 w-3.5 animate-spin" />
                Carregando 3D...
              </div>
            )}
            <div className="pointer-events-none absolute bottom-1.5 left-2 flex items-center gap-1 text-[10px] text-zinc-400 bg-zinc-900/80 px-1.5 py-0.5 rounded">
              <span>Arraste para girar · Roda para zoom</span>
            </div>
          </div>

          {/* Quick Specs Dashboard */}
          <div className="flex-1 grid grid-cols-2 md:grid-cols-4 gap-2">
            <div className="rounded-lg border border-zinc-800 bg-zinc-900/40 p-2.5 flex flex-col justify-between">
              <div className="flex items-center justify-between text-zinc-400 text-xs">
                <span>Velocidade Máxima</span>
                <Gauge className="h-4 w-4 text-amber-400" />
              </div>
              <div className="text-xl font-bold font-mono text-zinc-100">
                {activeVeh.transmission_max_velocity} <span className="text-xs text-zinc-400 font-normal">Km/h</span>
              </div>
            </div>

            <div className="rounded-lg border border-zinc-800 bg-zinc-900/40 p-2.5 flex flex-col justify-between">
              <div className="flex items-center justify-between text-zinc-400 text-xs">
                <span>Massa Total</span>
                <Weight className="h-4 w-4 text-sky-400" />
              </div>
              <div className="text-xl font-bold font-mono text-zinc-100">
                {activeVeh.f_mass} <span className="text-xs text-zinc-400 font-normal">Kg</span>
              </div>
            </div>

            <div className="rounded-lg border border-zinc-800 bg-zinc-900/40 p-2.5 flex flex-col justify-between">
              <div className="flex items-center justify-between text-zinc-400 text-xs">
                <span>Tração & Marchas</span>
                <Zap className="h-4 w-4 text-emerald-400" />
              </div>
              <div className="text-base font-bold font-mono text-zinc-100">
                {activeVeh.transmission_drive_type === "4" ? "4x4 Integral" : `${activeVeh.transmission_drive_type}WD`} · {activeVeh.transmission_gears} Marchas
              </div>
            </div>

            <div className="rounded-lg border border-zinc-800 bg-zinc-900/40 p-2.5 flex flex-col justify-between">
              <div className="flex items-center justify-between text-zinc-400 text-xs">
                <span>Valor de Compra</span>
                <DollarSign className="h-4 w-4 text-amber-400" />
              </div>
              <div className="text-xl font-bold font-mono text-zinc-100">
                $ {activeVeh.n_monetary_value.toLocaleString()}
              </div>
            </div>
          </div>
        </div>

        {/* Tab Navigation */}
        <div className="flex items-center gap-1 border-b border-zinc-800 bg-zinc-900/40 px-4 text-xs font-semibold overflow-x-auto">
          {[
            { id: "geral", label: "Geral & Dimensões", icon: Weight },
            { id: "tracao", label: "Tração & Pneus", icon: CircleDot },
            { id: "motor", label: "Motor & Marchas", icon: Zap },
            { id: "freios", label: "Freios & Direção", icon: Sliders },
            { id: "suspensao", label: "Suspensão", icon: MoveVertical },
            { id: "danos", label: "Danos, Preço & Luzes", icon: Shield },
            { id: "mflags", label: "Model Flags", icon: Flag },
            { id: "hflags", label: "Handling Flags", icon: SlidersHorizontal },
            ...(hasSpecialData ? [{ id: "especial", label: "Física Especial", icon: Sparkles }] : []),
          ].map((tab) => {
            const Icon = tab.icon;
            const isActive = activeTab === tab.id;
            return (
              <button
                key={tab.id}
                onClick={() => setActiveTab(tab.id as any)}
                className={`flex items-center gap-1.5 border-b-2 py-2 px-2.5 transition shrink-0 ${
                  isActive
                    ? "border-amber-500 text-amber-300 bg-amber-500/10"
                    : "border-transparent text-zinc-400 hover:text-zinc-200"
                }`}
              >
                <Icon className="h-3.5 w-3.5" />
                {tab.label}
              </button>
            );
          })}
        </div>

        {/* Tab Body */}
        <div className="min-h-0 flex-1 overflow-y-auto p-4 space-y-4">
          {/* TAB 1: Geral & Dimensões */}
          {activeTab === "geral" && (
            <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-3">
              <HandlingNumberField
                meta={{
                  key: "f_mass",
                  label: "Massa do Veículo (fMass)",
                  unit: "Kg",
                  icon: Weight,
                  min: 100,
                  max: 40000,
                  step: 10,
                  desc: "Peso bruto total do veículo em repouso.",
                  impact: "Carros mais pesados empurram outros veículos em batidas, mas demoram mais para acelerar e frear.",
                  safeRange: "1000.0 a 2500.0 Kg (Carros normais), até 25000.0 Kg (Tanques).",
                }}
                value={activeVeh.f_mass}
                onChange={(v) => updateField("f_mass", v)}
              />

              <HandlingNumberField
                meta={{
                  key: "f_turn_mass",
                  label: "Massa de Inércia em Curvas (fTurnMass)",
                  unit: "Kg",
                  icon: RotateCcw,
                  min: 50,
                  max: 200000,
                  step: 50,
                  desc: "Inércia rotacional ao realizar curvas e manobras.",
                  impact: "Se for muito alta, o carro parecerá lento para mudar de direção. Se for baixa, responderá imediatamente ao volante.",
                  safeRange: "Geralmente 1.5x a 3x o valor de fMass.",
                }}
                value={activeVeh.f_turn_mass}
                onChange={(v) => updateField("f_turn_mass", v)}
              />

              <HandlingNumberField
                meta={{
                  key: "f_drag_mult",
                  label: "Arrasto Aerodinâmico (fDragMult)",
                  unit: "mult",
                  icon: WindIcon,
                  min: 0.1,
                  max: 25.0,
                  step: 0.1,
                  desc: "Resistência do ar ao se deslocar em alta velocidade.",
                  impact: "Valores menores aumentam muito a velocidade final e o alcance. Valores altos freiam o carro pelo vento.",
                  safeRange: "1.0 a 3.0 para carros rápidos; 4.0 a 10.0 para caminhões.",
                }}
                value={activeVeh.f_drag_mult}
                onChange={(v) => updateField("f_drag_mult", v)}
              />

              <HandlingNumberField
                meta={{
                  key: "centre_of_mass_x",
                  label: "Centro de Massa Lateral (X)",
                  unit: "metros",
                  icon: Sliders,
                  min: -5.0,
                  max: 5.0,
                  step: 0.05,
                  desc: "Deslocamento lateral do centro de gravidade (esquerda/direita).",
                  impact: "Manter em 0.0 para carros simétricos. Valores diferentes fazem o carro puxar ou tombar para um lado.",
                  safeRange: "0.0 (padrão absoluto para veículos terrestres).",
                }}
                value={activeVeh.centre_of_mass_x}
                onChange={(v) => updateField("centre_of_mass_x", v)}
              />

              <HandlingNumberField
                meta={{
                  key: "centre_of_mass_y",
                  label: "Centro de Massa Longitudinal (Y)",
                  unit: "metros",
                  icon: Sliders,
                  min: -5.0,
                  max: 5.0,
                  step: 0.05,
                  desc: "Deslocamento frente/traseira do centro de gravidade.",
                  impact: "Valores positivos (>0) jogam o peso para a frente (mais estabilidade frontal). Negativos (<0) jogam o peso para trás.",
                  safeRange: "-0.5 a +0.5 metros.",
                }}
                value={activeVeh.centre_of_mass_y}
                onChange={(v) => updateField("centre_of_mass_y", v)}
              />

              <HandlingNumberField
                meta={{
                  key: "centre_of_mass_z",
                  label: "Centro de Massa Vertical / Altura (Z)",
                  unit: "metros",
                  icon: Sliders,
                  min: -2.0,
                  max: 2.0,
                  step: 0.05,
                  desc: "Altura do centro de gravidade do carro em relação ao piso.",
                  impact: "Valores mais baixos (negativos, ex: -0.3) evitam capotamento em curvas fechadas. Valores altos fazem o carro tombar facilmente.",
                  safeRange: "-0.4 a +0.2 metros.",
                }}
                value={activeVeh.centre_of_mass_z}
                onChange={(v) => updateField("centre_of_mass_z", v)}
              />

              <HandlingNumberField
                meta={{
                  key: "n_percent_submerged",
                  label: "Flutuabilidade (% Submerso)",
                  unit: "%",
                  icon: Droplets,
                  min: 5,
                  max: 120,
                  step: 1,
                  desc: "Percentual do volume do veículo que precisa entrar na água para ele afundar.",
                  impact: "Valores acima de 100% fazem o veículo afundar. Carros com 5% a 20% boiam como barcos.",
                  safeRange: "70% a 90% (carros normais); 10% a 30% para veículos anfíbios.",
                }}
                value={activeVeh.n_percent_submerged}
                onChange={(v) => updateField("n_percent_submerged", Math.round(v))}
              />
            </div>
          )}

          {/* TAB 2: Tração & Pneus */}
          {activeTab === "tracao" && (
            <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-3">
              <HandlingNumberField
                meta={{
                  key: "f_traction_multiplier",
                  label: "Multiplicador de Tração (Aderência)",
                  unit: "mult",
                  icon: CircleDot,
                  min: 0.2,
                  max: 3.0,
                  step: 0.05,
                  desc: "Aderência física direta dos pneus com o asfalto.",
                  impact: "Aumentar melhora curvas em alta velocidade como carro de corrida. Diminuir faz o carro derrapar fácil (drift).",
                  safeRange: "0.65 a 0.95 (carros comuns); 1.0 a 1.4 (superesportivos).",
                }}
                value={activeVeh.f_traction_multiplier}
                onChange={(v) => updateField("f_traction_multiplier", v)}
              />

              <HandlingNumberField
                meta={{
                  key: "f_traction_loss",
                  label: "Perda de Tração ao Derrapar",
                  unit: "ratio",
                  icon: CircleDot,
                  min: 0.1,
                  max: 1.0,
                  step: 0.02,
                  desc: "Quanto o pneu escorrega quando o limite de atrito é ultrapassado.",
                  impact: "Valores menores deixam o drift mais suave e controlável. Valores altos dão grip abrupto ao recuperar.",
                  safeRange: "0.70 a 0.90.",
                }}
                value={activeVeh.f_traction_loss}
                onChange={(v) => updateField("f_traction_loss", v)}
              />

              <HandlingNumberField
                meta={{
                  key: "f_traction_bias",
                  label: "Distribuição de Tração (Diant/Tras)",
                  unit: "bias",
                  icon: SlidersHorizontal,
                  min: 0.1,
                  max: 0.9,
                  step: 0.01,
                  desc: "Balanço de aderência entre as rodas dianteiras e traseiras.",
                  impact: "0.5 é 50/50 neutro. Menor que 0.5 dá mais aderência traseira (subesterço). Maior que 0.5 joga a traseira (sobreesterço/drift).",
                  safeRange: "0.45 a 0.55 (0.50 é o mais neutro).",
                }}
                value={activeVeh.f_traction_bias}
                onChange={(v) => updateField("f_traction_bias", v)}
              />
            </div>
          )}

          {/* TAB 3: Motor & Marchas */}
          {activeTab === "motor" && (
            <div className="space-y-4">
              <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-3">
                <HandlingNumberField
                  meta={{
                    key: "transmission_gears",
                    label: "Número de Marchas",
                    unit: "marchas",
                    icon: Zap,
                    min: 1,
                    max: 5,
                    step: 1,
                    desc: "Quantidade de marchas para a frente da transmissão.",
                    impact: "Mais marchas permitem trocas mais curtas e melhor aproveitamento da faixa de torque.",
                    safeRange: "3 a 5 marchas (1 para elétricos/carrinho RC).",
                  }}
                  value={activeVeh.transmission_gears}
                  onChange={(v) => updateField("transmission_gears", Math.round(v))}
                />

                <HandlingNumberField
                  meta={{
                    key: "transmission_max_velocity",
                    label: "Velocidade Máxima (fMaxVelocity)",
                    unit: "Km/h",
                    icon: Gauge,
                    min: 10,
                    max: 360,
                    step: 5,
                    desc: "Velocidade máxima teórica atingível pelo veículo em pista reta.",
                    impact: "Altera o limite de corte do motor e a velocidade do tráfego quando conduzido pela IA.",
                    safeRange: "140.0 a 240.0 Km/h.",
                  }}
                  value={activeVeh.transmission_max_velocity}
                  onChange={(v) => updateField("transmission_max_velocity", v)}
                />

                <HandlingNumberField
                  meta={{
                    key: "transmission_engine_acceleration",
                    label: "Aceleração do Motor",
                    unit: "ms^-2",
                    icon: Zap,
                    min: 1.0,
                    max: 80.0,
                    step: 1.0,
                    desc: "Força de aceleração linear aplicada às rodas motrizes.",
                    impact: "Valores mais altos fazem o carro disparar de 0 a 100 Km/h rapidamente.",
                    safeRange: "10.0 a 35.0 ms^-2.",
                  }}
                  value={activeVeh.transmission_engine_acceleration}
                  onChange={(v) => updateField("transmission_engine_acceleration", v)}
                />

                <HandlingNumberField
                  meta={{
                    key: "transmission_engine_inertia",
                    label: "Inércia do Motor",
                    unit: "inércia",
                    icon: RotateCcw,
                    min: 1.0,
                    max: 60.0,
                    step: 1.0,
                    desc: "Inércia mecânica do volante do motor.",
                    impact: "Valores menores dão resposta imediata ao acelerador. Valores altos dão sensação de motor pesado (caminhões).",
                    safeRange: "5.0 a 30.0.",
                  }}
                  value={activeVeh.transmission_engine_inertia}
                  onChange={(v) => updateField("transmission_engine_inertia", v)}
                />
              </div>

              {/* Drive type & Engine type selectors */}
              <div className="grid grid-cols-1 md:grid-cols-2 gap-3 pt-2">
                <div className="rounded-lg border border-zinc-800 bg-zinc-900/60 p-3">
                  <label className="block text-xs font-semibold text-zinc-300 mb-2 flex items-center gap-1.5">
                    <Zap className="h-4 w-4 text-amber-400" />
                    Tipo de Tração (Drive Type)
                  </label>
                  <div className="grid grid-cols-3 gap-2">
                    {[
                      { id: "F", label: "Dianteira (FWD)", desc: "Estável, subesterçante" },
                      { id: "R", label: "Traseira (RWD)", desc: "Esportivo, ideal para drift" },
                      { id: "4", label: "Integral (4x4 AWD)", desc: "Máxima tração e arrancada" },
                    ].map((d) => (
                      <button
                        key={d.id}
                        type="button"
                        onClick={() => updateField("transmission_drive_type", d.id)}
                        className={`rounded-lg border p-2 text-center transition ${
                          activeVeh.transmission_drive_type === d.id
                            ? "border-amber-500 bg-amber-500/20 text-amber-200"
                            : "border-zinc-800 bg-zinc-950 text-zinc-400 hover:text-zinc-200"
                        }`}
                      >
                        <div className="font-bold text-xs">{d.label}</div>
                        <div className="text-[10px] text-zinc-500 mt-0.5">{d.desc}</div>
                      </button>
                    ))}
                  </div>
                </div>

                <div className="rounded-lg border border-zinc-800 bg-zinc-900/60 p-3">
                  <label className="block text-xs font-semibold text-zinc-300 mb-2 flex items-center gap-1.5">
                    <Flame className="h-4 w-4 text-amber-400" />
                    Combustível / Motor (Engine Type)
                  </label>
                  <div className="grid grid-cols-3 gap-2">
                    {[
                      { id: "P", label: "Gasolina (Petrol)", desc: "Som tradicional e alta rotação" },
                      { id: "D", label: "Diesel", desc: "Torque em baixa rotação" },
                      { id: "E", label: "Elétrico (Electric)", desc: "Silencioso e sem marchas" },
                    ].map((e) => (
                      <button
                        key={e.id}
                        type="button"
                        onClick={() => updateField("transmission_engine_type", e.id)}
                        className={`rounded-lg border p-2 text-center transition ${
                          activeVeh.transmission_engine_type === e.id
                            ? "border-amber-500 bg-amber-500/20 text-amber-200"
                            : "border-zinc-800 bg-zinc-950 text-zinc-400 hover:text-zinc-200"
                        }`}
                      >
                        <div className="font-bold text-xs">{e.label}</div>
                        <div className="text-[10px] text-zinc-500 mt-0.5">{e.desc}</div>
                      </button>
                    ))}
                  </div>
                </div>
              </div>
            </div>
          )}

          {/* TAB 4: Freios & Direção */}
          {activeTab === "freios" && (
            <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-3">
              <HandlingNumberField
                meta={{
                  key: "f_brake_deceleration",
                  label: "Potência dos Freios (fBrakeDecel)",
                  unit: "ms^-2",
                  icon: Sliders,
                  min: 1.0,
                  max: 30.0,
                  step: 0.5,
                  desc: "Força de desaceleração ao pressionar o pedal de freio.",
                  impact: "Valores maiores param o carro em distâncias menores. Se for excessivo, trava as rodas imediatamente.",
                  safeRange: "5.0 a 15.0 ms^-2.",
                }}
                value={activeVeh.f_brake_deceleration}
                onChange={(v) => updateField("f_brake_deceleration", v)}
              />

              <HandlingNumberField
                meta={{
                  key: "f_brake_bias",
                  label: "Distribuição de Frenagem (Bias)",
                  unit: "bias",
                  icon: SlidersHorizontal,
                  min: 0.1,
                  max: 0.9,
                  step: 0.02,
                  desc: "Proporção de frenagem entre o eixo dianteiro e traseiro.",
                  impact: "Mais peso dianteiro (>0.5) dá estabilidade em frenagens em linha reta. Mais peso traseiro (<0.5) ajuda a soltar a traseira.",
                  safeRange: "0.45 a 0.65.",
                }}
                value={activeVeh.f_brake_bias}
                onChange={(v) => updateField("f_brake_bias", v)}
              />

              <HandlingNumberField
                meta={{
                  key: "f_steering_lock",
                  label: "Esterçamento Máximo (Steer Lock)",
                  unit: "graus",
                  icon: Navigation,
                  min: 15.0,
                  max: 60.0,
                  step: 1.0,
                  desc: "Ângulo máximo de esterçamento das rodas dianteiras ao girar o volante.",
                  impact: "Ângulos maiores (ex: 40° a 50°) facilitam manobras e curvas de 90° em alta velocidade (drift).",
                  safeRange: "25.0° a 40.0°.",
                }}
                value={activeVeh.f_steering_lock}
                onChange={(v) => updateField("f_steering_lock", v)}
              />

              {/* ABS toggle */}
              <div className="rounded-lg border border-zinc-800 bg-zinc-900/60 p-3 flex items-center justify-between">
                <div>
                  <div className="font-semibold text-xs text-zinc-200">Sistema ABS (Antitravamento)</div>
                  <div className="text-[10px] text-zinc-400">Impede as rodas de travarem sob frenagem brusca</div>
                </div>
                <button
                  type="button"
                  onClick={() => updateField("b_abs", activeVeh.b_abs === 1 ? 0 : 1)}
                  className={`flex h-6 w-11 items-center rounded-full p-1 transition ${
                    activeVeh.b_abs === 1 ? "bg-amber-500 justify-end" : "bg-zinc-800 justify-start"
                  }`}
                >
                  <div className="h-4 w-4 rounded-full bg-zinc-950 shadow-md" />
                </button>
              </div>
            </div>
          )}

          {/* TAB 5: Suspensão */}
          {activeTab === "suspensao" && (
            <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-3">
              <HandlingNumberField
                meta={{
                  key: "f_suspension_force_level",
                  label: "Rigidez da Mola (Force Level)",
                  unit: "nível",
                  icon: MoveVertical,
                  min: 0.5,
                  max: 6.0,
                  step: 0.1,
                  desc: "Dureza e rigidez das molas da suspensão.",
                  impact: "Molas duras deixam o carro esportivo e firme. Molas macias absorvem buracos mas fazem o carro rolar em curvas.",
                  safeRange: "1.0 a 3.0.",
                }}
                value={activeVeh.f_suspension_force_level}
                onChange={(v) => updateField("f_suspension_force_level", v)}
              />

              <HandlingNumberField
                meta={{
                  key: "f_suspension_damping_level",
                  label: "Amortecimento (Damping)",
                  unit: "nível",
                  icon: MoveVertical,
                  min: 0.01,
                  max: 0.5,
                  step: 0.01,
                  desc: "Capacidade dos amortecedores de frear as oscilações da mola.",
                  impact: "Amortecimento baixo faz o carro ficar 'quicando'. Muito alto deixa a suspensão dura como pedra.",
                  safeRange: "0.05 a 0.20.",
                }}
                value={activeVeh.f_suspension_damping_level}
                onChange={(v) => updateField("f_suspension_damping_level", v)}
              />

              <HandlingNumberField
                meta={{
                  key: "f_suspension_high_spd_com_damp",
                  label: "Amortecimento em Alta Velocidade",
                  unit: "nível",
                  icon: MoveVertical,
                  min: 0.0,
                  max: 200.0,
                  step: 5.0,
                  desc: "Resistência a impactos rápidos e violentos contra o solo (lombadas, saltos).",
                  impact: "Evita que o chassi bata no asfalto ao pousar de saltos altos.",
                  safeRange: "0.0 a 50.0.",
                }}
                value={activeVeh.f_suspension_high_spd_com_damp}
                onChange={(v) => updateField("f_suspension_high_spd_com_damp", v)}
              />

              <HandlingNumberField
                meta={{
                  key: "f_suspension_upper_limit",
                  label: "Limite Superior / Extensão (m)",
                  unit: "metros",
                  icon: MoveVertical,
                  min: 0.05,
                  max: 1.0,
                  step: 0.02,
                  desc: "O quanto a roda pode descer em relação ao chassi quando aliviada.",
                  impact: "Valores maiores dão mais curso para terrenos irregulares (off-road).",
                  safeRange: "0.20 a 0.50 metros.",
                }}
                value={activeVeh.f_suspension_upper_limit}
                onChange={(v) => updateField("f_suspension_upper_limit", v)}
              />

              <HandlingNumberField
                meta={{
                  key: "f_suspension_lower_limit",
                  label: "Limite Inferior / Altura do Carro",
                  unit: "metros",
                  icon: MoveVertical,
                  min: -0.6,
                  max: 0.1,
                  step: 0.02,
                  desc: "Altura padrão de descanso da mola (rebaixa ou levanta o carro).",
                  impact: "Valores mais negativos (ex: -0.30) rebaixam o carro rente ao chão. Valores mais próximos de 0 erguem o carro.",
                  safeRange: "-0.35 a -0.10 metros.",
                }}
                value={activeVeh.f_suspension_lower_limit}
                onChange={(v) => updateField("f_suspension_lower_limit", v)}
              />

              <HandlingNumberField
                meta={{
                  key: "f_suspension_bias",
                  label: "Distribuição da Suspensão",
                  unit: "bias",
                  icon: SlidersHorizontal,
                  min: 0.1,
                  max: 0.9,
                  step: 0.02,
                  desc: "Balanço de rigidez entre a dianteira e a traseira.",
                  impact: "0.5 é 50/50. Valores menores deixam a traseira mais macia que a frente.",
                  safeRange: "0.40 a 0.60.",
                }}
                value={activeVeh.f_suspension_bias}
                onChange={(v) => updateField("f_suspension_bias", v)}
              />

              <HandlingNumberField
                meta={{
                  key: "f_suspension_anti_dive",
                  label: "Efeito Anti-Mergulho (Anti-Dive)",
                  unit: "mult",
                  icon: MoveVertical,
                  min: 0.0,
                  max: 2.0,
                  step: 0.05,
                  desc: "Resistência para evitar que a frente mergulhe para baixo em frenagens fortes.",
                  impact: "Evita que o carro raspe o para-choque no chão ao frear bruscamente.",
                  safeRange: "0.1 a 0.5.",
                }}
                value={activeVeh.f_suspension_anti_dive}
                onChange={(v) => updateField("f_suspension_anti_dive", v)}
              />
            </div>
          )}

          {/* TAB 6: Danos, Preço & Luzes */}
          {activeTab === "danos" && (
            <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-3">
              <HandlingNumberField
                meta={{
                  key: "f_collision_damage_multiplier",
                  label: "Multiplicador de Dano por Batida",
                  unit: "dano",
                  icon: Shield,
                  min: 0.05,
                  max: 5.0,
                  step: 0.05,
                  desc: "Quão frágil ou resistente a lataria é ao colidir contra objetos e carros.",
                  impact: "Valores menores (ex: 0.1) tornam o carro quase indestrutível. Valores altos amassam e explodem com facilidade.",
                  safeRange: "0.20 a 0.80.",
                }}
                value={activeVeh.f_collision_damage_multiplier}
                onChange={(v) => updateField("f_collision_damage_multiplier", v)}
              />

              <HandlingNumberField
                meta={{
                  key: "n_monetary_value",
                  label: "Valor Monetário ($)",
                  unit: "$",
                  icon: DollarSign,
                  min: 100,
                  max: 250000,
                  step: 500,
                  desc: "Preço de tabela do veículo no jogo (usado em missões, import/export e apreensões).",
                  impact: "Define a recompensa nas missões do guindaste e valor do carro no mundo.",
                  safeRange: "$ 5.000 a $ 110.000.",
                }}
                value={activeVeh.n_monetary_value}
                onChange={(v) => updateField("n_monetary_value", Math.round(v))}
              />

              <HandlingNumberField
                meta={{
                  key: "f_seat_offset_distance",
                  label: "Deslocamento do Assento",
                  unit: "m",
                  icon: Sliders,
                  min: 0.0,
                  max: 1.0,
                  step: 0.02,
                  desc: "Deslocamento da posição sentada do CJ em direção ao centro do carro.",
                  impact: "Ajusta se o motorista fica mais perto da porta ou do centro do habitáculo.",
                  safeRange: "0.15 a 0.40 m.",
                }}
                value={activeVeh.f_seat_offset_distance}
                onChange={(v) => updateField("f_seat_offset_distance", v)}
              />

              <div className="rounded-lg border border-zinc-800 bg-zinc-900/60 p-2.5">
                <label className="block text-xs font-semibold text-zinc-300 mb-1 flex items-center gap-1.5">
                  <Lightbulb className="h-3.5 w-3.5 text-amber-400" />
                  Faróis Dianteiros (Front Lights)
                </label>
                <select
                  value={activeVeh.front_lights}
                  onChange={(e) => updateField("front_lights", parseInt(e.target.value, 10) || 0)}
                  className="w-full rounded border border-zinc-700 bg-zinc-950 px-2 py-1 text-xs text-zinc-100 outline-none"
                >
                  <option value={0}>0 - Faróis Longos (Long)</option>
                  <option value={1}>1 - Faróis Pequenos (Small)</option>
                  <option value={2}>2 - Faróis Grandes (Big)</option>
                  <option value={3}>3 - Faróis Altos (Tall)</option>
                </select>
              </div>

              <div className="rounded-lg border border-zinc-800 bg-zinc-900/60 p-2.5">
                <label className="block text-xs font-semibold text-zinc-300 mb-1 flex items-center gap-1.5">
                  <Lightbulb className="h-3.5 w-3.5 text-amber-400" />
                  Lanternas Traseiras (Rear Lights)
                </label>
                <select
                  value={activeVeh.rear_lights}
                  onChange={(e) => updateField("rear_lights", parseInt(e.target.value, 10) || 0)}
                  className="w-full rounded border border-zinc-700 bg-zinc-950 px-2 py-1 text-xs text-zinc-100 outline-none"
                >
                  <option value={0}>0 - Lanternas Longas (Long)</option>
                  <option value={1}>1 - Lanternas Pequenas (Small)</option>
                  <option value={2}>2 - Lanternas Grandes (Big)</option>
                  <option value={3}>3 - Lanternas Altas (Tall)</option>
                </select>
              </div>

              <HandlingNumberField
                meta={{
                  key: "anim_group",
                  label: "Grupo de Animação (AnimGroup)",
                  unit: "id",
                  icon: Car,
                  min: 0,
                  max: 30,
                  step: 1,
                  desc: "ID das animações de abrir porta, entrar, sentar e dirigir o veículo.",
                  impact: "Define se o motorista sobe na caçamba, entra agachado ou pula direto.",
                  safeRange: "0 a 29.",
                }}
                value={activeVeh.anim_group}
                onChange={(v) => updateField("anim_group", Math.round(v))}
              />
            </div>
          )}

          {/* TAB 7: Model Flags */}
          {activeTab === "mflags" && (
            <div className="space-y-3">
              <div className="flex items-center justify-between border-b border-zinc-800 pb-2">
                <div>
                  <h3 className="text-xs font-bold text-zinc-200">Flags de Modelo (modelFlags)</h3>
                  <p className="text-[11px] text-zinc-400">
                    Propriedades geométricas, tipos de portas, escapamento e classificação do modelo.
                  </p>
                </div>
                <div className="flex items-center gap-2">
                  <span className="text-xs font-mono text-zinc-400">Código Hex:</span>
                  <input
                    type="text"
                    value={activeVeh.model_flags}
                    onChange={(e) => updateField("model_flags", e.target.value.toUpperCase())}
                    className="w-28 rounded border border-zinc-700 bg-zinc-950 px-2 py-1 font-mono text-xs font-bold text-amber-400 text-center uppercase outline-none focus:border-amber-500"
                  />
                </div>
              </div>

              <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-4 gap-2">
                {MODEL_FLAGS_DEFS.map((flag) => {
                  const isChecked = (modelFlagsVal & (1 << flag.bit)) !== 0;
                  return (
                    <button
                      key={flag.name}
                      type="button"
                      onClick={() => toggleFlag("model_flags", flag.bit)}
                      title={flag.desc}
                      className={`flex items-start gap-2 rounded-lg border p-2 text-left transition ${
                        isChecked
                          ? "border-amber-500/60 bg-amber-500/15 text-amber-200"
                          : "border-zinc-800 bg-zinc-900/40 text-zinc-400 hover:border-zinc-700 hover:text-zinc-300"
                      }`}
                    >
                      <div
                        className={`mt-0.5 flex h-4 w-4 shrink-0 items-center justify-center rounded border transition ${
                          isChecked ? "border-amber-500 bg-amber-500 text-zinc-950" : "border-zinc-700 bg-zinc-950"
                        }`}
                      >
                        {isChecked && <Check className="h-3 w-3 stroke-[3]" />}
                      </div>
                      <div className="min-w-0 flex-1">
                        <div className="font-semibold text-xs text-zinc-200 leading-tight">
                          {flag.label}
                        </div>
                        <div className="font-mono text-[9px] text-amber-400/80">{flag.name}</div>
                        <p className="text-[10px] text-zinc-400 leading-snug mt-1">{flag.desc}</p>
                      </div>
                    </button>
                  );
                })}
              </div>
            </div>
          )}

          {/* TAB 8: Handling Flags */}
          {activeTab === "hflags" && (
            <div className="space-y-3">
              <div className="flex items-center justify-between border-b border-zinc-800 pb-2">
                <div>
                  <h3 className="text-xs font-bold text-zinc-200">Flags de Dirigibilidade (handlingFlags)</h3>
                  <p className="text-[11px] text-zinc-400">
                    Comportamento especial de IA, nitro, hidráulica, largura de rodas e habilidades off-road.
                  </p>
                </div>
                <div className="flex items-center gap-2">
                  <span className="text-xs font-mono text-zinc-400">Código Hex:</span>
                  <input
                    type="text"
                    value={activeVeh.handling_flags}
                    onChange={(e) => updateField("handling_flags", e.target.value.toUpperCase())}
                    className="w-28 rounded border border-zinc-700 bg-zinc-950 px-2 py-1 font-mono text-xs font-bold text-amber-400 text-center uppercase outline-none focus:border-amber-500"
                  />
                </div>
              </div>

              <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-4 gap-2">
                {HANDLING_FLAGS_DEFS.map((flag) => {
                  const isChecked = (handlingFlagsVal & (1 << flag.bit)) !== 0;
                  return (
                    <button
                      key={flag.name}
                      type="button"
                      onClick={() => toggleFlag("handling_flags", flag.bit)}
                      title={flag.desc}
                      className={`flex items-start gap-2 rounded-lg border p-2 text-left transition ${
                        isChecked
                          ? "border-amber-500/60 bg-amber-500/15 text-amber-200"
                          : "border-zinc-800 bg-zinc-900/40 text-zinc-400 hover:border-zinc-700 hover:text-zinc-300"
                      }`}
                    >
                      <div
                        className={`mt-0.5 flex h-4 w-4 shrink-0 items-center justify-center rounded border transition ${
                          isChecked ? "border-amber-500 bg-amber-500 text-zinc-950" : "border-zinc-700 bg-zinc-950"
                        }`}
                      >
                        {isChecked && <Check className="h-3 w-3 stroke-[3]" />}
                      </div>
                      <div className="min-w-0 flex-1">
                        <div className="font-semibold text-xs text-zinc-200 leading-tight">
                          {flag.label}
                        </div>
                        <div className="font-mono text-[9px] text-amber-400/80">{flag.name}</div>
                        <p className="text-[10px] text-zinc-400 leading-snug mt-1">{flag.desc}</p>
                      </div>
                    </button>
                  );
                })}
              </div>
            </div>
          )}

          {/* TAB 9: Física Especial (Motos, Aeronaves, Barcos) */}
          {activeTab === "especial" && (
            <div className="space-y-4">
              {activeBike && (
                <div className="rounded-lg border border-emerald-500/40 bg-emerald-500/5 p-4 space-y-3">
                  <div className="flex items-center gap-2 text-emerald-300 font-bold text-sm">
                    <BikeIcon className="h-5 w-5" />
                    Parâmetros Exclusivos de Moto (!)
                  </div>
                  <div className="grid grid-cols-1 md:grid-cols-3 gap-3">
                    <div className="rounded bg-zinc-900/70 p-2 text-xs">
                      <div className="text-zinc-400">Ângulo Máximo de Inclinação (MaxLean)</div>
                      <div className="font-mono text-base font-bold text-emerald-400">{activeBike.max_lean}°</div>
                    </div>
                    <div className="rounded bg-zinc-900/70 p-2 text-xs">
                      <div className="text-zinc-400">Ângulo de Grau / Wheelie</div>
                      <div className="font-mono text-base font-bold text-emerald-400">{activeBike.wheelie_ang}°</div>
                    </div>
                    <div className="rounded bg-zinc-900/70 p-2 text-xs">
                      <div className="text-zinc-400">Ângulo de Stoppie (RL Invertido)</div>
                      <div className="font-mono text-base font-bold text-emerald-400">{activeBike.stoppie_ang}°</div>
                    </div>
                    <div className="rounded bg-zinc-900/70 p-2 text-xs">
                      <div className="text-zinc-400">Estabilidade ao Empinar (WheelieStab)</div>
                      <div className="font-mono text-base font-bold text-emerald-400">{activeBike.wheelie_stab_mult}</div>
                    </div>
                    <div className="rounded bg-zinc-900/70 p-2 text-xs">
                      <div className="text-zinc-400">Estabilidade no Stoppie</div>
                      <div className="font-mono text-base font-bold text-emerald-400">{activeBike.stoppie_stab_mult}</div>
                    </div>
                  </div>
                </div>
              )}

              {activeFlying && (
                <div className="rounded-lg border border-sky-500/40 bg-sky-500/5 p-4 space-y-3">
                  <div className="flex items-center gap-2 text-sky-300 font-bold text-sm">
                    <PlaneIcon className="h-5 w-5" />
                    Parâmetros Exclusivos de Aeronave ($)
                  </div>
                  <div className="grid grid-cols-1 md:grid-cols-3 gap-3">
                    <div className="rounded bg-zinc-900/70 p-2 text-xs">
                      <div className="text-zinc-400">Empuxo das Turbinas (Thrust)</div>
                      <div className="font-mono text-base font-bold text-sky-400">{activeFlying.thrust}</div>
                    </div>
                    <div className="rounded bg-zinc-900/70 p-2 text-xs">
                      <div className="text-zinc-400">Sustentação das Asas (FormLift)</div>
                      <div className="font-mono text-base font-bold text-sky-400">{activeFlying.form_lift}</div>
                    </div>
                    <div className="rounded bg-zinc-900/70 p-2 text-xs">
                      <div className="text-zinc-400">Estabilidade de Guinada (YawStab)</div>
                      <div className="font-mono text-base font-bold text-sky-400">{activeFlying.yaw_stab}</div>
                    </div>
                    <div className="rounded bg-zinc-900/70 p-2 text-xs">
                      <div className="text-zinc-400">Estabilidade de Rolamento (RollStab)</div>
                      <div className="font-mono text-base font-bold text-sky-400">{activeFlying.roll_stab}</div>
                    </div>
                    <div className="rounded bg-zinc-900/70 p-2 text-xs">
                      <div className="text-zinc-400">Estabilidade de Arfagem (PitchStab)</div>
                      <div className="font-mono text-base font-bold text-sky-400">{activeFlying.pitch_stab}</div>
                    </div>
                    <div className="rounded bg-zinc-900/70 p-2 text-xs">
                      <div className="text-zinc-400">Resistência do Vento (WindMult)</div>
                      <div className="font-mono text-base font-bold text-sky-400">{activeFlying.wind_mult}</div>
                    </div>
                  </div>
                </div>
              )}

              {activeBoat && (
                <div className="rounded-lg border border-cyan-500/40 bg-cyan-500/5 p-4 space-y-3">
                  <div className="flex items-center gap-2 text-cyan-300 font-bold text-sm">
                    <BoatIcon className="h-5 w-5" />
                    Parâmetros Exclusivos de Barco (%)
                  </div>
                  <div className="grid grid-cols-1 md:grid-cols-3 gap-3">
                    <div className="rounded bg-zinc-900/70 p-2 text-xs">
                      <div className="text-zinc-400">Empuxo Náutico Horizontal (Thrust Y)</div>
                      <div className="font-mono text-base font-bold text-cyan-400">{activeBoat.thrust_y}</div>
                    </div>
                    <div className="rounded bg-zinc-900/70 p-2 text-xs">
                      <div className="text-zinc-400">Força de Aquaplanagem</div>
                      <div className="font-mono text-base font-bold text-cyan-400">{activeBoat.aq_plane_force}</div>
                    </div>
                    <div className="rounded bg-zinc-900/70 p-2 text-xs">
                      <div className="text-zinc-400">Limite de Aquaplanagem</div>
                      <div className="font-mono text-base font-bold text-cyan-400">{activeBoat.aq_plane_limit}</div>
                    </div>
                    <div className="rounded bg-zinc-900/70 p-2 text-xs">
                      <div className="text-zinc-400">Multiplicador de Som de Ondas</div>
                      <div className="font-mono text-base font-bold text-cyan-400">{activeBoat.wave_audio_mult}</div>
                    </div>
                  </div>
                </div>
              )}
            </div>
          )}
        </div>
      </div>
    </div>
  );
}

function WindIcon({ className }: { className?: string }) {
  return (
    <svg
      className={className}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="2"
      strokeLinecap="round"
      strokeLinejoin="round"
    >
      <path d="M17.7 7.7a2.5 2.5 0 1 1 1.8 4.3H2" />
      <path d="M9.6 4.6A2 2 0 1 1 11 8H2" />
      <path d="M12.6 19.4A2 2 0 1 0 14 16H2" />
    </svg>
  );
}
