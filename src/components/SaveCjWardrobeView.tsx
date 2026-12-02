import React, { useEffect, useMemo, useRef, useState } from "react";
import * as THREE from "three";
import {
  Check,
  Loader2,
  Pause,
  Play,
  RotateCcw,
  Search,
  Shirt,
  Sparkles,
  Store,
  Trash2,
  User,
} from "lucide-react";
import {
  dataApi,
  type ShoppingDatDto,
  type ShoppingItem,
} from "../api/dataApi";
import { regionApi } from "../api/regionApi";
import {
  gtaUppercaseCrc32,
  type SaveGameData,
  type SavePlayerClothes,
} from "../api/savegameApi";
import { buildDffSceneGraph } from "../utils/threeBuilders";
import {
  CJ_BASE_SKIN,
  type CjSkinPart,
  compositeTexturesOverSkin,
  pickCjBaseSkin,
  cjBodyWeights,
  applyCjBodyBuild,
} from "../utils/skinningEngine";
import type { DecodedRgbaTexture } from "../types/viewport";
import {
  adaptiveThumbBgClass,
  isometricThumbRenderer,
  type ThumbRenderOptions,
  type ThumbResult,
} from "../utils/isometricThumbRenderer";

interface SaveCjWardrobeViewProps {
  data: SaveGameData;
  onUpdateClothes: (nextClothes: SavePlayerClothes) => void;
  notify: (kind: "ok" | "err", msg: string) => void;
}

/**
 * Mapping between shopping.dat `item_type_id` (0..17) and `CPedClothesDesc`:
 * - texture_keys[0..17] matches `item_type_id` directly!
 * - model_keys[0..9] maps:
 *   0(Torso)->0, 1(Head)->1, 2(Legs)->3, 3(Feet)->4,
 *   13(Necklace)->5, 14(Watch)->6, 15(Glasses)->7, 16(Hat)->8, 17(Special)->9
 *   (Tattoos 4..12 only set texture_keys[4..12] and have no model_key!)
 */
function bodyPartToModelKeyIdx(bodyPart: number): number | null {
  switch (bodyPart) {
    case 0: return 0; // Torso
    case 1: return 1; // Head / Hair
    case 2: return 3; // Legs
    case 3: return 4; // Feet / Shoes
    case 13: return 5; // Necklace
    case 14: return 6; // Watch
    case 15: return 7; // Glasses
    case 16: return 8; // Hat
    case 17: return 9; // Special Outfit
    default: return null; // 4..12 = Tattoos (texture only)
  }
}

const BODY_PART_LABELS: Record<number, string> = {
  0: "Camisa / Torso",
  1: "Cabelo / Cabeça",
  2: "Calça / Pernas",
  3: "Tênis / Pés",
  4: "Tatuagem (Braço Sup. Esq.)",
  5: "Tatuagem (Braço Inf. Esq.)",
  6: "Tatuagem (Braço Sup. Dir.)",
  7: "Tatuagem (Braço Inf. Dir.)",
  8: "Tatuagem (Costas)",
  9: "Tatuagem (Peito Esq.)",
  10: "Tatuagem (Peito Dir.)",
  11: "Tatuagem (Barriga)",
  12: "Tatuagem (Lombar)",
  13: "Corrente / Colar",
  14: "Relógio",
  15: "Óculos",
  16: "Chapéu / Boné",
  17: "Roupa Especial",
};

const SHOP_TABS: Array<{ id: string; label: string; match: (shopName: string, kind: string) => boolean }> = [
  { id: "all", label: "Todas", match: () => true },
  {
    id: "binco",
    label: "Binco",
    match: (s) => {
      const l = s.toLowerCase();
      return l === "cschp" || l.includes("binco");
    },
  },
  {
    id: "prolaps",
    label: "ProLaps",
    match: (s) => {
      const l = s.toLowerCase();
      return l === "cssprt" || l.includes("prolaps");
    },
  },
  {
    id: "suburban",
    label: "Sub Urban",
    match: (s) => {
      const l = s.toLowerCase();
      return l === "lacs1" || l.includes("suburb");
    },
  },
  {
    id: "zip",
    label: "ZIP",
    match: (s) => {
      const l = s.toLowerCase();
      return l === "clothgp" || l.includes("zip");
    },
  },
  {
    id: "victim",
    label: "Victim",
    match: (s) => {
      const l = s.toLowerCase();
      return l === "csdesgn" || l.includes("victim");
    },
  },
  {
    id: "ds",
    label: "Didier Sachs",
    match: (s) => {
      const l = s.toLowerCase();
      return l === "csexl" || l.includes("didier") || l.includes("sachs");
    },
  },
  {
    id: "uniform",
    label: "Uniformes",
    match: (s) => s.toLowerCase().includes("uniform"),
  },
  {
    id: "barber",
    label: "Barbearias",
    match: (s, k) => k === "haircut" || s.toLowerCase().includes("barber") || s.toLowerCase().includes("hair"),
  },
  {
    id: "tattoo",
    label: "Tatuagens",
    match: (s, k) => k === "tattoo" || s.toLowerCase().includes("tatto"),
  },
];

const CLOTH_THUMB_OPTS: ThumbRenderOptions = {
  angle: "ne",
  lightingMode: "studio",
  wireframe: false,
  // Clothes live in player.img; names like `coach` also exist in gta3.img (the bus).
  sourceImg: "player.img",
};

const ClothItemThumb: React.FC<{ dff: string; txd: string }> = ({ dff, txd }) => {
  const wrapRef = useRef<HTMLDivElement | null>(null);
  const [inView, setInView] = useState(false);
  const key = isometricThumbRenderer.makeKey(dff.toLowerCase(), txd.toLowerCase(), CLOTH_THUMB_OPTS, 0);
  const cachedInit = isometricThumbRenderer.getCachedResult(key) ?? null;
  const [thumb, setThumb] = useState<ThumbResult | null>(cachedInit);
  const [status, setStatus] = useState<"idle" | "loading" | "ready" | "missing">(
    cachedInit ? "ready" : "idle"
  );

  useEffect(() => {
    const el = wrapRef.current;
    if (!el) return;
    const obs = new IntersectionObserver(
      (entries) => {
        if (entries.some((e) => e.isIntersecting)) {
          setInView(true);
          obs.disconnect();
        }
      },
      { rootMargin: "160px" }
    );
    obs.observe(el);
    return () => obs.disconnect();
  }, []);

  useEffect(() => {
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
      .requestThumbnailWithContrast(dff.toLowerCase(), txd.toLowerCase(), CLOTH_THUMB_OPTS, 0)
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
  }, [dff, txd, key, inView]);

  const bgClass = adaptiveThumbBgClass(thumb?.bgTone ?? "neutral");
  return (
    <div
      ref={wrapRef}
      className={`w-full h-24 rounded-lg border border-zinc-800 overflow-hidden flex items-center justify-center ${bgClass}`}
    >
      {thumb?.dataUrl ? (
        <img src={thumb.dataUrl} alt={txd} className="w-full h-full object-contain" draggable={false} />
      ) : status === "loading" ? (
        <Loader2 className="w-4 h-4 animate-spin text-zinc-500" />
      ) : (
        <Shirt className="w-6 h-6 text-zinc-600" />
      )}
    </div>
  );
};

const TattooMiniThumb: React.FC<{ tattooName: string }> = ({ tattooName }) => {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const [ready, setReady] = useState(false);

  useEffect(() => {
    let cancelled = false;
    dataApi
      .getTattooTextureRgba(tattooName)
      .then((res) => {
        if (cancelled || !canvasRef.current) return;
        const cvs = canvasRef.current;
        cvs.width = res.width;
        cvs.height = res.height;
        const ctx = cvs.getContext("2d");
        if (!ctx) return;
        ctx.fillStyle = "#ffffff";
        ctx.fillRect(0, 0, res.width, res.height);
        const tmp = document.createElement("canvas");
        tmp.width = res.width;
        tmp.height = res.height;
        const tctx = tmp.getContext("2d");
        if (tctx) {
          const img = tctx.createImageData(res.width, res.height);
          img.data.set(res.rgba);
          tctx.putImageData(img, 0, 0);
          ctx.drawImage(tmp, 0, 0);
        }
        setReady(true);
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, [tattooName]);

  return (
    <div className="w-full h-24 rounded-lg border border-zinc-300 bg-white overflow-hidden flex items-center justify-center p-1">
      <canvas
        ref={canvasRef}
        className={`max-w-full max-h-full object-contain ${ready ? "opacity-100" : "opacity-0"}`}
      />
      {!ready && <Sparkles className="w-5 h-5 text-zinc-400 absolute" />}
    </div>
  );
};

interface EquippedPartPair {
  slotLabel: string;
  dff: string;
  txd: string;
  /** Body part whose bare skin the game paints under this item's transparent areas. */
  skin?: CjSkinPart;
}

/** Full-body 3D CJ Viewer assembling all currently equipped clothes/hair/accessories from player.img! */
const CjFullBody3DViewer: React.FC<{ parts: EquippedPartPair[]; fat: number; muscle: number }> = ({
  parts,
  fat,
  muscle,
}) => {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const [loading, setLoading] = useState(false);
  const [autoSpin, setAutoSpin] = useState(true);
  const autoSpinRef = useRef(true);
  const resetCamRef = useRef<(() => void) | null>(null);

  useEffect(() => {
    autoSpinRef.current = autoSpin;
  }, [autoSpin]);

  const partsKey = useMemo(
    () => parts.map((p) => `${p.dff.toLowerCase()}:${p.txd.toLowerCase()}`).join("|"),
    [parts]
  );
  // Body build mix from the save's fat/muscle stats (same formula as the game).
  const body = useMemo(() => cjBodyWeights(fat, muscle), [fat, muscle]);
  const bodyKey = `${body.normal.toFixed(3)}:${body.fat.toFixed(3)}:${body.ripped.toFixed(3)}`;

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;

    const width = canvas.clientWidth || 340;
    const height = canvas.clientHeight || 420;

    const renderer = new THREE.WebGLRenderer({ canvas, antialias: true, alpha: true });
    renderer.setSize(width, height, false);
    renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
    renderer.outputColorSpace = THREE.SRGBColorSpace;

    const scene = new THREE.Scene();
    scene.background = new THREE.Color(0x101217);

    const camera = new THREE.PerspectiveCamera(36, width / height, 0.1, 100);

    scene.add(new THREE.AmbientLight(0xffffff, 1.05));
    const keyLight = new THREE.DirectionalLight(0xfff5e6, 1.35);
    keyLight.position.set(3, 6, 5);
    scene.add(keyLight);
    const rimLight = new THREE.DirectionalLight(0x88b4ff, 0.7);
    rimLight.position.set(-4, 3, -4);
    scene.add(rimLight);

    // Showroom pedestal disc
    const disc = new THREE.Mesh(
      new THREE.CylinderGeometry(0.75, 0.82, 0.06, 36),
      new THREE.MeshStandardMaterial({ color: 0x1e2028, metalness: 0.4, roughness: 0.5 })
    );
    disc.position.y = -0.03;
    scene.add(disc);

    // Ped DFFs in player.img are already oriented +Y up in RenderWare skeleton space
    const gtaRoot = new THREE.Group();
    gtaRoot.rotation.set(0, 0, 0);
    scene.add(gtaRoot);

    let isMouseDown = false;
    let prevX = 0;
    let prevY = 0;
    let lookAtY = 0.95;
    let defaultRadius = 3.2;
    const spherical = { radius: 3.2, theta: 0.25, phi: Math.PI * 0.44 };

    const updateCameraPos = () => {
      camera.position.x = spherical.radius * Math.sin(spherical.phi) * Math.sin(spherical.theta);
      camera.position.y = lookAtY + spherical.radius * Math.cos(spherical.phi);
      camera.position.z = spherical.radius * Math.sin(spherical.phi) * Math.cos(spherical.theta);
      camera.lookAt(0, lookAtY, 0);
    };
    updateCameraPos();

    resetCamRef.current = () => {
      spherical.radius = defaultRadius;
      spherical.theta = 0.25;
      spherical.phi = Math.PI * 0.44;
      updateCameraPos();
    };

    const onMouseDown = (e: MouseEvent) => {
      isMouseDown = true;
      prevX = e.clientX;
      prevY = e.clientY;
    };
    const onMouseMove = (e: MouseEvent) => {
      if (!isMouseDown) return;
      spherical.theta -= (e.clientX - prevX) * 0.012;
      spherical.phi = Math.max(0.15, Math.min(Math.PI - 0.15, spherical.phi - (e.clientY - prevY) * 0.01));
      prevX = e.clientX;
      prevY = e.clientY;
      updateCameraPos();
    };
    const onMouseUp = () => {
      isMouseDown = false;
    };
    const onWheel = (e: WheelEvent) => {
      e.preventDefault();
      e.stopPropagation();
      spherical.radius = Math.max(1.2, Math.min(7.5, spherical.radius + e.deltaY * 0.0025));
      updateCameraPos();
    };

    canvas.addEventListener("mousedown", onMouseDown);
    window.addEventListener("mousemove", onMouseMove);
    window.addEventListener("mouseup", onMouseUp);
    canvas.addEventListener("wheel", onWheel, { passive: false });

    const resizeObs = new ResizeObserver(() => {
      const w = canvas.clientWidth;
      const h = canvas.clientHeight;
      if (w > 0 && h > 0) {
        renderer.setSize(w, h, false);
        camera.aspect = w / h;
        camera.updateProjectionMatrix();
      }
    });
    resizeObs.observe(canvas);

    let disposables: Array<{ dispose: () => void }> = [];
    let cancelled = false;
    setLoading(true);

    // Bare skin per body part, loaded once: the game (CClothesBuilder) paints it under the
    // transparent areas of clothing textures (vest shoulders/arms, cut-off legs, ...).
    const skinCache = new Map<CjSkinPart, Promise<DecodedRgbaTexture | null>>();
    const baseSkin = (part: CjSkinPart) => {
      let p = skinCache.get(part);
      if (!p) {
        const src = CJ_BASE_SKIN[part];
        p = regionApi
          .getModelPreview(src.dff, src.txd)
          .then((b) => pickCjBaseSkin(b.textures, part, body))
          .catch(() => null);
        skinCache.set(part, p);
      }
      return p;
    };

    // Load all CJ body/clothing DFF+TXD parts in parallel and assemble into gtaRoot
    Promise.all(
      parts.map(async (p) => {
        try {
          const raw = await regionApi.getModelPreview(
            p.dff.toLowerCase(),
            p.txd.toLowerCase(),
            "player.img",
          );
          const bundle = raw.clump ? { ...raw, clump: applyCjBodyBuild(raw.clump, body) } : raw;
          if (p.skin && p.txd.toLowerCase() === CJ_BASE_SKIN[p.skin].txd) {
            // Bare skin part: blend torso / torso_fat / torso_ripped like the game does.
            const skin = pickCjBaseSkin(bundle.textures, p.skin, body);
            if (skin) {
              const textures = new Map(bundle.textures);
              textures.set(CJ_BASE_SKIN[p.skin].tex, skin);
              return { part: p, bundle: { ...bundle, textures } };
            }
          }
          const cutout = [...bundle.textures.values()].some((t) => t.hasAlpha);
          if (p.skin && cutout && p.txd.toLowerCase() !== CJ_BASE_SKIN[p.skin].txd) {
            const skin = await baseSkin(p.skin);
            if (skin) return { part: p, bundle: { ...bundle, textures: compositeTexturesOverSkin(bundle.textures, skin) } };
          }
          return { part: p, bundle };
        } catch {
          return null;
        }
      })
    )
      .then((results) => {
        if (cancelled) return;
        const bodyGroup = new THREE.Group();
        for (const r of results) {
          if (!r?.bundle?.clump) continue;
          const built = buildDffSceneGraph(r.bundle.clump, r.bundle.textures, {
            lightingMode: "studio",
            nightBlend: 0.85,
            wireframe: false,
            backfaceCulling: false,
            show2dfx: false,
            hiddenAtomics: new Set(),
          });
          disposables.push(...built.disposables);
          bodyGroup.add(built.root);
        }
        gtaRoot.add(bodyGroup);
        gtaRoot.updateMatrixWorld(true);

        const box = new THREE.Box3().setFromObject(gtaRoot);
        if (!box.isEmpty()) {
          const center = box.getCenter(new THREE.Vector3());
          gtaRoot.position.set(-center.x, -box.min.y, -center.z);
          const size = box.getSize(new THREE.Vector3());
          lookAtY = size.y * 0.52;
          defaultRadius = Math.max(size.y * 1.75, 2.6);
          spherical.radius = defaultRadius;
          updateCameraPos();
        }
        setLoading(false);
      })
      .catch(() => {
        if (!cancelled) setLoading(false);
      });

    let rafId = 0;
    const animate = () => {
      rafId = requestAnimationFrame(animate);
      if (autoSpinRef.current && !isMouseDown) {
        spherical.theta += 0.005;
        updateCameraPos();
      }
      renderer.render(scene, camera);
    };
    animate();

    return () => {
      cancelled = true;
      cancelAnimationFrame(rafId);
      resizeObs.disconnect();
      canvas.removeEventListener("mousedown", onMouseDown);
      window.removeEventListener("mousemove", onMouseMove);
      window.removeEventListener("mouseup", onMouseUp);
      canvas.removeEventListener("wheel", onWheel);
      for (const d of disposables) d.dispose();
      renderer.dispose();
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [partsKey, bodyKey]);

  return (
    <div className="relative rounded-xl border border-zinc-800 bg-[#101217] overflow-hidden h-[430px] w-full overscroll-contain">
      <canvas ref={canvasRef} className="w-full h-full block cursor-grab active:cursor-grabbing" />

      <div className="absolute top-2.5 left-3 pointer-events-none flex items-center gap-1.5">
        <span className="rounded-md bg-zinc-950/85 border border-zinc-800 px-2 py-0.5 text-[11px] font-bold text-amber-300 flex items-center gap-1">
          <User className="w-3.5 h-3.5" /> CJ 3D Completo (player.img)
        </span>
      </div>

      <div className="absolute top-2.5 right-2.5 flex items-center gap-1">
        <button
          type="button"
          onClick={() => setAutoSpin((s) => !s)}
          className="p-1.5 rounded-md bg-zinc-950/85 border border-zinc-800 text-zinc-300 hover:text-amber-300"
          title={autoSpin ? "Pausar rotação" : "Girar CJ automaticamente"}
        >
          {autoSpin ? <Pause className="w-3.5 h-3.5" /> : <Play className="w-3.5 h-3.5" />}
        </button>
        <button
          type="button"
          onClick={() => resetCamRef.current?.()}
          className="p-1.5 rounded-md bg-zinc-950/85 border border-zinc-800 text-zinc-300 hover:text-amber-300"
          title="Resetar câmera"
        >
          <RotateCcw className="w-3.5 h-3.5" />
        </button>
      </div>

      <div className="absolute bottom-2 left-3 pointer-events-none text-[10px] text-zinc-500">
        Arraste p/ girar 360° · Scroll p/ dar zoom no CJ
      </div>

      {loading && (
        <div className="absolute inset-0 bg-zinc-950/60 flex items-center justify-center gap-2 text-xs text-zinc-200">
          <Loader2 className="w-4 h-4 animate-spin text-amber-400" />
          Montando roupas no CJ 3D...
        </div>
      )}
    </div>
  );
};

export const SaveCjWardrobeView: React.FC<SaveCjWardrobeViewProps> = ({
  data,
  onUpdateClothes,
  notify,
}) => {
  const [shoppingDto, setShoppingDto] = useState<ShoppingDatDto | null>(null);
  const [loadingShop, setLoadingShop] = useState(true);
  const [shopError, setShopError] = useState<string | null>(null);
  const [activeShopTab, setActiveShopTab] = useState<string>("all");
  const [bodyPartFilter, setBodyPartFilter] = useState<string>("all");
  const [search, setSearch] = useState("");

  useEffect(() => {
    let alive = true;
    setLoadingShop(true);
    setShopError(null);
    dataApi
      .loadShoppingDat(true)
      .then((dto) => {
        if (alive) {
          setShoppingDto(dto);
          setLoadingShop(false);
        }
      })
      .catch((e) => {
        if (alive) {
          setShopError(String(e));
          setLoadingShop(false);
        }
      });
    return () => {
      alive = false;
    };
  }, []);

  // Index all wearable shopping.dat items (clothes, haircut, tattoo) + shop membership + CRC32 lookup
  const { wearableItems, byTexHash, byModelHash, shopMembership } = useMemo(() => {
    const items: ShoppingItem[] = [];
    const texMap = new Map<number, ShoppingItem>();
    const modMap = new Map<number, ShoppingItem>();
    const shopMap = new Map<string, string[]>();

    if (shoppingDto?.file) {
      for (const sh of shoppingDto.file.shops) {
        for (const itName of sh.items) {
          const low = itName.toLowerCase();
          const list = shopMap.get(low) ?? [];
          list.push(sh.name);
          shopMap.set(low, list);
        }
      }
      for (const it of shoppingDto.file.prices) {
        if (it.kind !== "cloth" && it.kind !== "haircut" && it.kind !== "tattoo") {
          continue;
        }
        items.push(it);
        texMap.set(gtaUppercaseCrc32(it.name), it);
        if (it.model_name) {
          modMap.set(gtaUppercaseCrc32(it.model_name), it);
        }
      }
    }
    return {
      wearableItems: items,
      byTexHash: texMap,
      byModelHash: modMap,
      shopMembership: shopMap,
    };
  }, [shoppingDto]);

  const clothes: SavePlayerClothes = data.clothes ?? {
    model_keys: new Array(10).fill(0),
    texture_keys: new Array(18).fill(0),
  };

  // Resolve current equipped 3D parts for CJ Full-Body Viewer
  const equipped3DParts = useMemo<EquippedPartPair[]>(() => {
    const resolvePair = (
      texSlot: number,
      modSlot: number,
      fallbackDff: string,
      fallbackTxd: string,
      slotLabel: string,
      required: boolean,
      skin?: CjSkinPart
    ): EquippedPartPair | null => {
      const pair = resolveItem(texSlot, modSlot, fallbackDff, fallbackTxd, slotLabel, required);
      return pair && skin ? { ...pair, skin } : pair;
    };
    const resolveItem = (
      texSlot: number,
      modSlot: number,
      fallbackDff: string,
      fallbackTxd: string,
      slotLabel: string,
      required: boolean
    ): EquippedPartPair | null => {
      const th = clothes.texture_keys[texSlot] ?? 0;
      const mh = clothes.model_keys[modSlot] ?? 0;
      const itemByTex = th ? byTexHash.get(th) : undefined;
      const itemByMod = mh ? byModelHash.get(mh) : undefined;
      if (itemByTex) {
        return {
          slotLabel,
          dff: itemByTex.model_name || fallbackDff,
          txd: itemByTex.name,
        };
      }
      if (itemByMod) {
        return {
          slotLabel,
          dff: itemByMod.model_name || fallbackDff,
          txd: itemByMod.name,
        };
      }
      if (!required) return null;
      return { slotLabel, dff: fallbackDff, txd: fallbackTxd };
    };

    // If Special Outfit (slot 17 / model 9) is active, render it + head!
    const special = resolvePair(17, 9, "", "", "Especial", false);
    const head = resolvePair(1, 1, "head", "player_face", "Cabeça/Cabelo", true, "head")!;

    if (special) {
      return [head, special];
    }

    const list: EquippedPartPair[] = [];
    const torso = resolvePair(0, 0, "torso", "player_torso", "Torso", true, "torso");
    const legs = resolvePair(2, 3, "legs", "player_legs", "Pernas", true, "legs");
    const feet = resolvePair(3, 4, "feet", "feet", "Pés", true, "feet");
    if (torso) list.push(torso);
    list.push(head);
    list.push({ slotLabel: "Mãos", dff: "hands", txd: "hands" });
    if (legs) list.push(legs);
    if (feet) list.push(feet);

    // Optional accessories
    const neck = resolvePair(13, 5, "", "", "Corrente", false);
    const watch = resolvePair(14, 6, "", "", "Relógio", false);
    const glasses = resolvePair(15, 7, "", "", "Óculos", false);
    const hat = resolvePair(16, 8, "", "", "Chapéu", false);
    if (neck) list.push(neck);
    if (watch) list.push(watch);
    if (glasses) list.push(glasses);
    if (hat) list.push(hat);

    return list;
  }, [clothes, byTexHash, byModelHash]);

  const equipItem = (item: ShoppingItem) => {
    const bodyPart = item.item_type_id ?? (item.kind === "haircut" ? 1 : 0);
    const nextMod = [...clothes.model_keys];
    const nextTex = [...clothes.texture_keys];
    while (nextMod.length < 10) nextMod.push(0);
    while (nextTex.length < 18) nextTex.push(0);

    // Equipping regular clothes clears Special Outfit (slot 17)
    if (bodyPart !== 17 && bodyPart <= 3) {
      nextMod[9] = 0;
      nextTex[17] = 0;
    }

    nextTex[bodyPart] = gtaUppercaseCrc32(item.name);
    const mIdx = bodyPartToModelKeyIdx(bodyPart);
    if (mIdx !== null) {
      const dff = item.model_name || item.name;
      nextMod[mIdx] = gtaUppercaseCrc32(dff);
    }

    onUpdateClothes({ model_keys: nextMod, texture_keys: nextTex });
    notify(
      "ok",
      `CJ vestiu "${item.name}" (${BODY_PART_LABELS[bodyPart] ?? `Slot ${bodyPart}`})! Clique em "Salvar Savegame" para gravar.`
    );
  };

  const clearSlot = (bodyPart: number) => {
    const nextMod = [...clothes.model_keys];
    const nextTex = [...clothes.texture_keys];
    while (nextMod.length < 10) nextMod.push(0);
    while (nextTex.length < 18) nextTex.push(0);

    // Reset base body parts to bare CJ defaults; accessories & tattoos to 0
    if (bodyPart === 0) {
      nextMod[0] = gtaUppercaseCrc32("torso");
      nextTex[0] = gtaUppercaseCrc32("player_torso");
    } else if (bodyPart === 1) {
      nextMod[1] = gtaUppercaseCrc32("head");
      nextTex[1] = gtaUppercaseCrc32("player_face");
    } else if (bodyPart === 2) {
      nextMod[3] = gtaUppercaseCrc32("legs");
      nextTex[2] = gtaUppercaseCrc32("player_legs");
    } else if (bodyPart === 3) {
      nextMod[4] = gtaUppercaseCrc32("feet");
      nextTex[3] = gtaUppercaseCrc32("feet");
    } else {
      nextTex[bodyPart] = 0;
      const mIdx = bodyPartToModelKeyIdx(bodyPart);
      if (mIdx !== null) nextMod[mIdx] = 0;
    }
    onUpdateClothes({ model_keys: nextMod, texture_keys: nextTex });
  };

  const filteredItems = useMemo(() => {
    const q = search.trim().toLowerCase();
    const shopTab = SHOP_TABS.find((t) => t.id === activeShopTab) ?? SHOP_TABS[0]!;
    return wearableItems.filter((it) => {
      const shops = shopMembership.get(it.name.toLowerCase()) ?? [];
      if (activeShopTab !== "all") {
        const matchesShop =
          shops.some((s) => shopTab.match(s, it.kind)) || shopTab.match("", it.kind);
        if (!matchesShop) return false;
      }
      const bp = it.item_type_id ?? (it.kind === "haircut" ? 1 : 0);
      if (bodyPartFilter !== "all") {
        if (bodyPartFilter === "tattoos") {
          if (it.kind !== "tattoo" && !(bp >= 4 && bp <= 12)) return false;
        } else if (String(bp) !== bodyPartFilter) {
          return false;
        }
      }
      if (q) {
        const hay = `${it.name} ${it.model_name ?? ""} ${it.nametag} ${BODY_PART_LABELS[bp] ?? ""}`.toLowerCase();
        if (!hay.includes(q)) return false;
      }
      return true;
    });
  }, [wearableItems, shopMembership, activeShopTab, bodyPartFilter, search]);

  const activeTattoos = [4, 5, 6, 7, 8, 9, 10, 11, 12]
    .map((slot) => {
      const h = clothes.texture_keys[slot] ?? 0;
      if (!h) return null;
      const found = byTexHash.get(h);
      return { slot, label: BODY_PART_LABELS[slot]!, name: found?.name ?? `0x${h.toString(16).toUpperCase()}` };
    })
    .filter((x): x is { slot: number; label: string; name: string } => Boolean(x));

  return (
    <div className="grid grid-cols-1 xl:grid-cols-12 gap-4">
      {/* LEFT: Full-Body 3D CJ + Equipped Outfit Summary */}
      <div className="xl:col-span-5 space-y-3">
        <CjFullBody3DViewer parts={equipped3DParts} fat={data.stats.fat} muscle={data.stats.muscle} />

        {/* Equipped Slots */}
        <div className="rounded-xl border border-zinc-800 bg-zinc-900/70 p-3 space-y-2">
          <div className="text-xs font-bold text-amber-300 flex items-center gap-1.5">
            <Shirt className="w-3.5 h-3.5" /> Visual Atual do CJ (Block 2 — CPedClothesDesc)
          </div>
          <div className="grid grid-cols-1 sm:grid-cols-2 gap-1.5">
            {[0, 1, 2, 3, 13, 14, 15, 16, 17].map((bp) => {
              const th = clothes.texture_keys[bp] ?? 0;
              const item = th ? byTexHash.get(th) : undefined;
              const label = item?.name ?? (th ? `0x${th.toString(16).toUpperCase()}` : "Padrão / Nenhum");
              return (
                <div
                  key={bp}
                  className="flex items-center justify-between gap-1.5 rounded-lg border border-zinc-800 bg-zinc-950/70 px-2.5 py-1.5 text-[11px]"
                >
                  <div className="min-w-0">
                    <div className="text-[9px] uppercase text-zinc-500">{BODY_PART_LABELS[bp]}</div>
                    <div className="font-mono text-zinc-200 truncate">{label}</div>
                  </div>
                  {th !== 0 && (
                    <button
                      type="button"
                      onClick={() => clearSlot(bp)}
                      className="p-1 rounded text-zinc-500 hover:bg-zinc-800 hover:text-red-400 shrink-0"
                      title="Remover / voltar ao padrão"
                    >
                      <Trash2 className="w-3 h-3" />
                    </button>
                  )}
                </div>
              );
            })}
          </div>

          {activeTattoos.length > 0 && (
            <div className="pt-2 border-t border-zinc-800 space-y-1">
              <div className="text-[10px] font-bold uppercase text-pink-400">
                Tatuagens Ativas ({activeTattoos.length})
              </div>
              <div className="flex flex-wrap gap-1">
                {activeTattoos.map((t) => (
                  <span
                    key={t.slot}
                    className="inline-flex items-center gap-1 rounded bg-pink-500/15 border border-pink-500/30 px-2 py-0.5 text-[10px] text-pink-200"
                  >
                    {t.name}
                    <button
                      type="button"
                      onClick={() => clearSlot(t.slot)}
                      className="hover:text-white"
                      title={`Remover ${t.label}`}
                    >
                      ×
                    </button>
                  </span>
                ))}
              </div>
            </div>
          )}
        </div>
      </div>

      {/* RIGHT: Official GTA SA Clothing Stores, Barbers & Tattoo Parlors */}
      <div className="xl:col-span-7 rounded-xl border border-zinc-800 bg-zinc-900/70 p-3.5 flex flex-col space-y-3">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex items-center gap-2">
            <Store className="w-4 h-4 text-amber-400" />
            <h3 className="text-xs font-bold text-zinc-100">
              Lojas de Roupas, Barbearias & Tatuagens (shopping.dat)
            </h3>
          </div>
          <span className="text-[11px] font-mono text-zinc-400">
            {filteredItems.length} itens
          </span>
        </div>

        {/* Store Tabs */}
        <div className="flex flex-wrap gap-1">
          {SHOP_TABS.map((tab) => (
            <button
              key={tab.id}
              type="button"
              onClick={() => setActiveShopTab(tab.id)}
              className={`px-2.5 py-1 rounded-md text-[11px] font-semibold border transition ${
                activeShopTab === tab.id
                  ? "border-amber-400 bg-amber-500/20 text-amber-200"
                  : "border-zinc-800 bg-zinc-950 text-zinc-400 hover:text-zinc-200"
              }`}
            >
              {tab.label}
            </button>
          ))}
        </div>

        {/* Search + Body Part Filter */}
        <div className="flex flex-wrap items-center gap-2">
          <div className="relative flex-1 min-w-[180px]">
            <Search className="w-3.5 h-3.5 text-zinc-500 absolute left-2.5 top-1/2 -translate-y-1/2" />
            <input
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder="Buscar roupa, cabelo, boné, óculos, tatuagem..."
              className="w-full rounded-lg border border-zinc-800 bg-zinc-950 pl-8 pr-3 py-1.5 text-xs text-zinc-200 focus:outline-none focus:border-amber-500/60"
            />
          </div>
          <select
            value={bodyPartFilter}
            onChange={(e) => setBodyPartFilter(e.target.value)}
            className="rounded-lg border border-zinc-800 bg-zinc-950 px-2.5 py-1.5 text-xs text-zinc-200"
          >
            <option value="all">Todas as peças</option>
            <option value="0">Camisas / Torso</option>
            <option value="1">Cabelos / Barbearia</option>
            <option value="2">Calças / Shorts</option>
            <option value="3">Tênis / Sapatos</option>
            <option value="16">Chapéus / Bonés</option>
            <option value="15">Óculos</option>
            <option value="13">Correntes</option>
            <option value="14">Relógios</option>
            <option value="tattoos">Tatuagens</option>
            <option value="17">Roupas Especiais</option>
          </select>
        </div>

        {/* Store Showcase Grid */}
        {loadingShop ? (
          <div className="flex items-center justify-center py-12 gap-2 text-xs text-zinc-400">
            <Loader2 className="w-5 h-5 animate-spin text-amber-400" />
            Carregando lojas de shopping.dat...
          </div>
        ) : shopError ? (
          <div className="rounded-xl border border-red-500/30 bg-red-500/10 p-4 text-xs text-red-300 text-center">
            Abra a pasta do GTA San Andreas no topo do GTA Studio para carregar as lojas de roupas (`data/shopping.dat`) e os modelos 3D (`models/player.img`).
          </div>
        ) : (
          <div className="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 gap-2 max-h-[540px] overflow-y-auto pr-1">
            {filteredItems.slice(0, 120).map((it) => {
              const bp = it.item_type_id ?? (it.kind === "haircut" ? 1 : 0);
              const isEquipped = (clothes.texture_keys[bp] ?? 0) === gtaUppercaseCrc32(it.name);
              const isTattoo = it.kind === "tattoo" || (bp >= 4 && bp <= 12);

              return (
                <button
                  key={`${it.name}_${bp}`}
                  type="button"
                  onClick={() => equipItem(it)}
                  className={`group rounded-xl border p-2 text-left transition flex flex-col gap-1.5 ${
                    isEquipped
                      ? "border-emerald-400 bg-emerald-500/15 shadow"
                      : "border-zinc-800 bg-zinc-950/70 hover:border-amber-500/50 hover:bg-zinc-900"
                  }`}
                >
                  <div className="relative w-full">
                    {isTattoo ? (
                      <TattooMiniThumb tattooName={it.name} />
                    ) : (
                      <ClothItemThumb dff={it.model_name || it.name} txd={it.name} />
                    )}
                    {isEquipped && (
                      <span className="absolute top-1 right-1 rounded-full bg-emerald-500 text-zinc-950 p-0.5 shadow">
                        <Check className="w-3 h-3" />
                      </span>
                    )}
                  </div>

                  <div className="min-w-0">
                    <div className="text-[11px] font-bold text-zinc-100 truncate">
                      {it.name}
                    </div>
                    <div className="text-[9px] text-zinc-500 truncate flex items-center justify-between gap-1">
                      <span>{BODY_PART_LABELS[bp] ?? `Slot ${bp}`}</span>
                      <span className="font-mono text-emerald-400">${it.price}</span>
                    </div>
                  </div>
                </button>
              );
            })}
            {filteredItems.length > 120 && (
              <div className="col-span-full text-center text-[11px] text-zinc-500 py-2">
                Mostrando 120 de {filteredItems.length} itens — use a busca ou filtre por loja/peça acima.
              </div>
            )}
          </div>
        )}
      </div>
    </div>
  );
};
