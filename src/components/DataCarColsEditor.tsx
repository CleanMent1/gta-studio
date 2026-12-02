import React, { useState, useEffect, useMemo, useCallback, useRef } from "react";
import { confirmGameWrite } from "../lib/gameWriteConfirm";
import * as THREE from "three";
import {
  Car,
  Palette,
  Search,
  Save,
  RotateCcw,
  Plus,
  Trash2,
  FolderSync,
  Layers,
  Check,
  Paintbrush,
  AlertTriangle,
  RefreshCw,
} from "lucide-react";
import {
  dataApi,
  CarColsFile,
  CarColor,
} from "../api/dataApi";
import { regionApi } from "../api/regionApi";
import { buildDffSceneGraph } from "../utils/threeBuilders";
import type { GameCatalog } from "../types/catalog";
import type { ImgState } from "../types/img";
import {
  isometricThumbRenderer,
  adaptiveThumbBgClass,
  type ThumbRenderOptions,
  type ThumbResult,
} from "../utils/isometricThumbRenderer";

interface DataCarColsEditorProps {
  catalog: GameCatalog | null;
  img: ImgState | null;
  onNotify?: (message: string, type: "success" | "error" | "info") => void;
}

interface VehicleMiniThumbProps {
  vehicleName: string;
  canRender3D: boolean;
  colors?: {
    color1?: [number, number, number];
    color2?: [number, number, number];
    color3?: [number, number, number];
    color4?: [number, number, number];
  };
}

const VEH_THUMB_OPTS: ThumbRenderOptions = {
  angle: "ne",
  lightingMode: "studio",
  wireframe: false,
};

function VehicleMiniThumb({
  vehicleName,
  canRender3D,
  colors,
}: VehicleMiniThumbProps) {
  const wrapRef = useRef<HTMLDivElement | null>(null);
  const [inView, setInView] = useState(false);

  const opts = useMemo(
    () => ({
      ...VEH_THUMB_OPTS,
      vehicleColors: colors,
    }),
    [colors]
  );

  const key = isometricThumbRenderer.makeKey(vehicleName, vehicleName, opts, 0);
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
    const obs = new IntersectionObserver(
      (entries) => {
        if (entries.some((e) => e.isIntersecting)) {
          setInView(true);
          obs.disconnect();
        }
      },
      { rootMargin: "200px" }
    );
    obs.observe(el);
    return () => obs.disconnect();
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
      .requestThumbnailWithContrast(vehicleName, vehicleName, opts, 0)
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
  }, [canRender3D, inView, key, opts, vehicleName]);

  const bgTone = thumb?.bgTone ?? "neutral";
  const bgClass = adaptiveThumbBgClass(bgTone);

  return (
    <div
      ref={wrapRef}
      className={`relative w-10 h-10 rounded-lg shrink-0 overflow-hidden flex items-center justify-center border ${bgClass}`}
    >
      {status === "ready" && thumb ? (
        <img
          src={thumb.dataUrl}
          alt={vehicleName}
          className="w-full h-full object-contain pointer-events-none drop-shadow-sm"
          loading="lazy"
        />
      ) : status === "loading" ? (
        <RefreshCw className="w-3.5 h-3.5 text-amber-400 animate-spin opacity-60" />
      ) : (
        <Car className="w-5 h-5 text-amber-500/50" />
      )}
    </div>
  );
}

export const DataCarColsEditor: React.FC<DataCarColsEditorProps> = ({
  catalog,
  img,
  onNotify,
}) => {
  const [fileData, setFileData] = useState<CarColsFile | null>(null);
  const [initialData, setInitialData] = useState<CarColsFile | null>(null);
  const [loading, setLoading] = useState<boolean>(true);
  const [saving, setSaving] = useState<boolean>(false);
  const [preferModLoader, setPreferModLoader] = useState<boolean>(true);

  // Active view tab: "vehicles" or "palette"
  const [activeTab, setActiveTab] = useState<"vehicles" | "palette">("vehicles");

  // Selected vehicle & variation
  const [selectedVehicleName, setSelectedVehicleName] = useState<string>("infernus");
  const [selectedVariationIndex, setSelectedVariationIndex] = useState<number>(0);
  const [activeColorSlot, setActiveColorSlot] = useState<number>(0); // 0 = color 1, 1 = color 2, etc.

  // Search & filters
  const [searchVeh, setSearchVeh] = useState<string>("");
  const [filterQuadOnly, setFilterQuadOnly] = useState<boolean>(false);
  const [searchPalette, setSearchPalette] = useState<string>("");

  // Real-time custom color editing in color picker
  const [customHex, setCustomHex] = useState<string>("#FFFFFF");

  // 3D Canvas Viewport refs
  const canvasContainerRef = useRef<HTMLDivElement | null>(null);
  const threeRendererRef = useRef<THREE.WebGLRenderer | null>(null);
  const threeSceneRef = useRef<THREE.Scene | null>(null);
  const threeCameraRef = useRef<THREE.PerspectiveCamera | null>(null);
  const gtaRootRef = useRef<THREE.Group | null>(null);
  const animFrameIdRef = useRef<number | null>(null);
  const [sceneReady, setSceneReady] = useState<boolean>(false);
  const [is3DLoaded, setIs3DLoaded] = useState<boolean>(false);
  const [loading3D, setLoading3D] = useState<boolean>(false);
  const currentModelRef = useRef<string | null>(null);
  const disposablesRef = useRef<Array<{ dispose: () => void }>>([]);
  const isDraggingRef = useRef<boolean>(false);
  const lastMousePosRef = useRef<{ x: number; y: number }>({ x: 0, y: 0 });
  const cameraOrbitRef = useRef<{ theta: number; phi: number; radius: number }>({
    theta: -Math.PI * 0.75, // -135 degrees (visão frontal 3/4 estilo showroom)
    phi: Math.PI / 3,       // 60 graus de elevação
    radius: 5,
  });

  // Load carcols.dat
  const loadData = useCallback(
    async (fromModLoader: boolean) => {
      setLoading(true);
      try {
        const res = await dataApi.loadCarCols(fromModLoader);
        setFileData(res);
        setInitialData(JSON.parse(JSON.stringify(res)));
        if (res.cars.length > 0 && !res.cars.some((c) => c.vehicle_name === selectedVehicleName)) {
          setSelectedVehicleName(res.cars[0].vehicle_name);
        }
      } catch (err) {
        console.error("Erro ao carregar carcols.dat:", err);
        onNotify?.(`Erro ao carregar carcols.dat: ${String(err)}`, "error");
      } finally {
        setLoading(false);
      }
    },
    [onNotify, selectedVehicleName]
  );

  useEffect(() => {
    loadData(preferModLoader);
  }, [loadData, preferModLoader]);

  // Lookup map for palette colors: `id -> CarColor`
  const colorMap = useMemo(() => {
    const map = new Map<number, CarColor>();
    if (!fileData) return map;
    for (const c of fileData.colors) {
      map.set(c.id, c);
    }
    return map;
  }, [fileData]);

  // Active selected car
  const activeCar = useMemo(() => {
    if (!fileData) return null;
    return (
      fileData.cars.find(
        (c) => c.vehicle_name.toLowerCase() === selectedVehicleName.toLowerCase()
      ) ?? fileData.cars[0] ?? null
    );
  }, [fileData, selectedVehicleName]);

  // Active variation for active car
  const activeVariation = useMemo(() => {
    if (!activeCar || activeCar.variations.length === 0) return null;
    return activeCar.variations[selectedVariationIndex] ?? activeCar.variations[0];
  }, [activeCar, selectedVariationIndex]);

  // Filtered vehicles list
  const filteredCars = useMemo(() => {
    if (!fileData) return [];
    const q = searchVeh.trim().toLowerCase();
    return fileData.cars.filter((c) => {
      if (filterQuadOnly && !c.is_quad) return false;
      if (!q) return true;
      return c.vehicle_name.toLowerCase().includes(q);
    });
  }, [fileData, searchVeh, filterQuadOnly]);

  // Filtered palette list
  const filteredPalette = useMemo(() => {
    if (!fileData) return [];
    const q = searchPalette.trim().toLowerCase();
    if (!q) return fileData.colors;
    return fileData.colors.filter(
      (c) =>
        c.id.toString().includes(q) ||
        c.name.toLowerCase().includes(q) ||
        c.radio_voice.toLowerCase().includes(q) ||
        c.hex.toLowerCase().includes(q)
    );
  }, [fileData, searchPalette]);

  // Resolve RGB values of active variation colors
  const activeVariationRgb = useMemo(() => {
    if (!activeVariation) return [];
    return activeVariation.colors.map((colorId) => {
      const c = colorMap.get(colorId);
      return c ? [c.r, c.g, c.b] as [number, number, number] : [255, 255, 255] as [number, number, number];
    });
  }, [activeVariation, colorMap]);

  // Sync customHex when active color slot or variation changes
  useEffect(() => {
    if (!activeVariation) return;
    const colorId = activeVariation.colors[activeColorSlot];
    const c = colorMap.get(colorId);
    if (c) {
      setCustomHex(c.hex);
    }
  }, [activeVariation, activeColorSlot, colorMap]);

  // Assign a palette color to the active color slot of current variation
  const assignColorToActiveSlot = useCallback(
    (colorId: number) => {
      if (!fileData || !activeCar || !activeVariation) return;
      const slot = activeColorSlot;

      setFileData((prev) => {
        if (!prev) return null;
        const newCars = prev.cars.map((car) => {
          if (car.vehicle_name.toLowerCase() !== activeCar.vehicle_name.toLowerCase()) {
            return car;
          }
          const newVariations = car.variations.map((v, vIdx) => {
            if (vIdx !== selectedVariationIndex) return v;
            const newColors = [...v.colors];
            newColors[slot] = colorId;
            return { ...v, colors: newColors };
          });
          return { ...car, variations: newVariations };
        });
        return { ...prev, cars: newCars };
      });

      // Update 3D car mesh colors immediately
      const chosen = colorMap.get(colorId);
      if (chosen && gtaRootRef.current) {
        const slot1Based = slot + 1;
        gtaRootRef.current.traverse((obj) => {
          if ((obj as THREE.Mesh).isMesh && obj.userData?.carColorSlot === slot1Based) {
            const mesh = obj as THREE.Mesh;
            const mat = mesh.material as THREE.MeshStandardMaterial;
            if (mat && mat.color) {
              mat.color.setRGB(chosen.r / 255, chosen.g / 255, chosen.b / 255);
              mat.needsUpdate = true;
            }
          }
        });
      }
    },
    [fileData, activeCar, activeVariation, activeColorSlot, selectedVariationIndex, colorMap]
  );

  // Add a new color variation to active vehicle
  const addVariation = useCallback(() => {
    if (!fileData || !activeCar) return;
    const defaultColors = activeCar.is_quad ? [0, 0, 0, 0] : [0, 0];
    const baseVariation = activeCar.variations[activeCar.variations.length - 1];
    const colorsToAdd = baseVariation ? [...baseVariation.colors] : defaultColors;

    setFileData((prev) => {
      if (!prev) return null;
      const newCars = prev.cars.map((car) => {
        if (car.vehicle_name.toLowerCase() !== activeCar.vehicle_name.toLowerCase()) {
          return car;
        }
        return {
          ...car,
          variations: [...car.variations, { colors: colorsToAdd }],
        };
      });
      return { ...prev, cars: newCars };
    });
    setSelectedVariationIndex(activeCar.variations.length);
    onNotify?.("Nova variação de cor adicionada ao veículo!", "success");
  }, [fileData, activeCar, onNotify]);

  // Remove a variation
  const removeVariation = useCallback(
    (index: number) => {
      if (!fileData || !activeCar || activeCar.variations.length <= 1) {
        onNotify?.("O veículo deve ter pelo menos uma variação de cor.", "info");
        return;
      }
      setFileData((prev) => {
        if (!prev) return null;
        const newCars = prev.cars.map((car) => {
          if (car.vehicle_name.toLowerCase() !== activeCar.vehicle_name.toLowerCase()) {
            return car;
          }
          const newVars = car.variations.filter((_, idx) => idx !== index);
          return { ...car, variations: newVars };
        });
        return { ...prev, cars: newCars };
      });
      setSelectedVariationIndex((prev) => Math.max(0, Math.min(prev, activeCar.variations.length - 2)));
      onNotify?.("Variação de cor removida.", "info");
    },
    [fileData, activeCar, onNotify]
  );

  // Add new color to global palette
  const addNewColorToPalette = useCallback(() => {
    if (!fileData) return;
    const newId = fileData.colors.length;
    // Parse customHex
    const hex = customHex.replace("#", "");
    const r = parseInt(hex.substring(0, 2), 16) || 255;
    const g = parseInt(hex.substring(2, 4), 16) || 255;
    const b = parseInt(hex.substring(4, 6), 16) || 255;

    const newColor: CarColor = {
      id: newId,
      r,
      g,
      b,
      name: `Personalizada ${newId}`,
      radio_voice: "custom",
      hex: customHex.toUpperCase(),
    };

    setFileData((prev) => {
      if (!prev) return null;
      return {
        ...prev,
        colors: [...prev.colors, newColor],
      };
    });
    assignColorToActiveSlot(newId);
    onNotify?.(`Nova cor #${newId} adicionada à paleta global com sucesso!`, "success");
  }, [fileData, customHex, assignColorToActiveSlot, onNotify]);

  // Update RGB of an existing color in the palette
  const updatePaletteColorRgb = useCallback(
    (colorId: number, hexStr: string) => {
      if (!fileData) return;
      const cleanHex = hexStr.replace("#", "");
      if (cleanHex.length !== 6) return;
      const r = parseInt(cleanHex.substring(0, 2), 16);
      const g = parseInt(cleanHex.substring(2, 4), 16);
      const b = parseInt(cleanHex.substring(4, 6), 16);
      if (isNaN(r) || isNaN(g) || isNaN(b)) return;

      setFileData((prev) => {
        if (!prev) return null;
        const newColors = prev.colors.map((c) => {
          if (c.id !== colorId) return c;
          return {
            ...c,
            r,
            g,
            b,
            hex: `#${cleanHex.toUpperCase()}`,
          };
        });
        return { ...prev, colors: newColors };
      });

      // Se a variação ativa do carro usa esta cor, atualiza o 3D imediatamente
      if (activeVariation && gtaRootRef.current) {
        activeVariation.colors.forEach((cId, idx) => {
          if (cId === colorId) {
            const slot1Based = idx + 1;
            gtaRootRef.current?.traverse((obj) => {
              if ((obj as THREE.Mesh).isMesh && obj.userData?.carColorSlot === slot1Based) {
                const mesh = obj as THREE.Mesh;
                const mat = mesh.material as THREE.MeshStandardMaterial;
                if (mat && mat.color) {
                  mat.color.setRGB(r / 255, g / 255, b / 255);
                  mat.needsUpdate = true;
                }
              }
            });
          }
        });
      }
    },
    [fileData, activeVariation]
  );

  // Undo changes
  const handleUndo = useCallback(() => {
    if (!initialData) return;
    setFileData(JSON.parse(JSON.stringify(initialData)));
    onNotify?.("Alterações revertidas para o estado original carregado.", "info");
  }, [initialData, onNotify]);

  // Save to ModLoader
  const handleSaveModLoader = useCallback(async () => {
    if (!fileData) return;
    setSaving(true);
    try {
      const res = await dataApi.saveCarColsModLoader(fileData);
      const savedPath = res.saved_files[0] ?? "modloader/gta-studio/data/carcols.dat";
      setFileData((prev) =>
        prev
          ? {
              ...prev,
              modloader_path: savedPath,
              loaded_from_modloader: true,
            }
          : null
      );
      setInitialData(JSON.parse(JSON.stringify(fileData)));
      isometricThumbRenderer.clearCache();
      onNotify?.(
        `carcols.dat salvo com sucesso no ModLoader! (${savedPath})`,
        "success"
      );
    } catch (err) {
      console.error("Erro ao salvar no ModLoader:", err);
      onNotify?.(`Erro ao salvar no ModLoader: ${String(err)}`, "error");
    } finally {
      setSaving(false);
    }
  }, [fileData, onNotify]);

  // Save Direct (.bak)
  const handleSaveDirect = useCallback(async () => {
    if (!fileData) return;
    if (!(await confirmGameWrite("data/carcols.dat"))) return;
    setSaving(true);
    try {
      const backupPath = await dataApi.saveCarColsDirect(fileData);
      setInitialData(JSON.parse(JSON.stringify(fileData)));
      isometricThumbRenderer.clearCache();
      onNotify?.(
        `carcols.dat salvo diretamente em data/! Backup criado em: ${backupPath}`,
        "success"
      );
    } catch (err) {
      console.error("Erro ao salvar direto:", err);
      onNotify?.(`Erro ao salvar direto: ${String(err)}`, "error");
    } finally {
      setSaving(false);
    }
  }, [fileData, onNotify]);

  // Has unsaved changes
  const hasChanges = useMemo(() => {
    if (!fileData || !initialData) return false;
    return JSON.stringify(fileData) !== JSON.stringify(initialData);
  }, [fileData, initialData]);

  // Setup 3D Scene in canvasContainerRef
  useEffect(() => {
    if (loading || activeTab !== "vehicles") {
      setSceneReady(false);
      return;
    }
    const container = canvasContainerRef.current;
    if (!container) return;

    // Initialize Three.js renderer
    const width = container.clientWidth || 400;
    const height = container.clientHeight || 300;

    const renderer = new THREE.WebGLRenderer({
      antialias: true,
      alpha: true,
      powerPreference: "high-performance",
    });
    renderer.setSize(width, height);
    renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
    renderer.outputColorSpace = THREE.SRGBColorSpace;
    container.innerHTML = "";
    container.appendChild(renderer.domElement);
    threeRendererRef.current = renderer;

    const scene = new THREE.Scene();
    threeSceneRef.current = scene;

    const camera = new THREE.PerspectiveCamera(38, width / height, 0.1, 100);
    threeCameraRef.current = camera;

    // Studio Lighting for car metallic highlights
    const ambLight = new THREE.AmbientLight(0xffffff, 0.95);
    scene.add(ambLight);

    const dirLight1 = new THREE.DirectionalLight(0xffffff, 1.4);
    dirLight1.position.set(5, 8, 5);
    scene.add(dirLight1);

    const dirLight2 = new THREE.DirectionalLight(0x90b0ff, 0.7);
    dirLight2.position.set(-5, 4, -5);
    scene.add(dirLight2);

    const gtaRoot = new THREE.Group();
    gtaRoot.rotation.x = -Math.PI / 2; // GTA Z-up -> Three.js Y-up
    scene.add(gtaRoot);
    gtaRootRef.current = gtaRoot;

    // Initial camera orbit: front-left 3/4 showroom angle
    cameraOrbitRef.current = {
      theta: -Math.PI * 0.75, // -135 degrees (visão frontal 3/4 estilo showroom)
      phi: Math.PI / 3,       // 60 graus de elevação
      radius: 5,
    };

    // Render loop
    const renderScene = () => {
      if (threeRendererRef.current && threeSceneRef.current && threeCameraRef.current) {
        // Orbit camera positioning
        const { theta, phi, radius } = cameraOrbitRef.current;
        const x = radius * Math.sin(phi) * Math.sin(theta);
        const y = radius * Math.cos(phi);
        const z = radius * Math.sin(phi) * Math.cos(theta);
        threeCameraRef.current.position.set(x, y, z);
        threeCameraRef.current.lookAt(0, 0, 0);

        threeRendererRef.current.render(threeSceneRef.current, threeCameraRef.current);
      }
      animFrameIdRef.current = requestAnimationFrame(renderScene);
    };
    renderScene();

    // Resize observer
    const resizeObserver = new ResizeObserver(() => {
      if (!canvasContainerRef.current || !threeRendererRef.current || !threeCameraRef.current)
        return;
      const w = canvasContainerRef.current.clientWidth;
      const h = canvasContainerRef.current.clientHeight;
      if (w > 0 && h > 0) {
        threeCameraRef.current.aspect = w / h;
        threeCameraRef.current.updateProjectionMatrix();
        threeRendererRef.current.setSize(w, h);
      }
    });
    resizeObserver.observe(container);

    setSceneReady(true);

    return () => {
      setSceneReady(false);
      resizeObserver.disconnect();
      if (animFrameIdRef.current !== null) {
        cancelAnimationFrame(animFrameIdRef.current);
      }
      renderer.dispose();
      container.innerHTML = "";
    };
  }, [loading, activeTab]);

  // Mouse Orbit controls on the 3D car preview container
  const handleMouseDown = (e: React.MouseEvent) => {
    isDraggingRef.current = true;
    lastMousePosRef.current = { x: e.clientX, y: e.clientY };
  };

  const handleMouseMove = (e: React.MouseEvent) => {
    if (!isDraggingRef.current) return;
    const deltaX = e.clientX - lastMousePosRef.current.x;
    const deltaY = e.clientY - lastMousePosRef.current.y;
    lastMousePosRef.current = { x: e.clientX, y: e.clientY };

    cameraOrbitRef.current.theta -= deltaX * 0.008;
    cameraOrbitRef.current.phi = Math.max(
      0.1,
      Math.min(Math.PI / 2 - 0.05, cameraOrbitRef.current.phi - deltaY * 0.008)
    );
  };

  const handleMouseUp = () => {
    isDraggingRef.current = false;
  };

  const handleWheel = (e: React.WheelEvent) => {
    e.preventDefault();
    cameraOrbitRef.current.radius = Math.max(
      2.0,
      Math.min(15.0, cameraOrbitRef.current.radius + e.deltaY * 0.005)
    );
  };

  // Helper to update car colors in place on loaded meshes
  const updateCarMeshColors = useCallback((colors: [number, number, number][]) => {
    if (!gtaRootRef.current) return;
    gtaRootRef.current.traverse((obj) => {
      const mesh = obj as THREE.Mesh;
      const slot = mesh.userData?.carColorSlot as number | undefined;
      if (mesh.isMesh && slot && slot >= 1 && slot <= 4) {
        const rgb = colors[slot - 1];
        if (rgb) {
          const mat = mesh.material as THREE.MeshStandardMaterial;
          if (mat && mat.color) {
            mat.color.setRGB(rgb[0] / 255, rgb[1] / 255, rgb[2] / 255);
            mat.needsUpdate = true;
          }
        }
      }
    });
  }, []);

  // Load and render the 3D vehicle model whenever selectedVehicleName or activeVariation changes
  useEffect(() => {
    if (!activeCar || !sceneReady || !gtaRootRef.current) return;
    let isCancelled = false;

    // Se o mesmo modelo já estiver carregado no 3D, apenas atualiza as cores instantaneamente!
    if (
      currentModelRef.current === activeCar.vehicle_name.toLowerCase() &&
      is3DLoaded
    ) {
      updateCarMeshColors(activeVariationRgb);
      return;
    }

    const loadVehicle3D = async () => {
      setLoading3D(true);
      try {
        const modelName = activeCar.vehicle_name;
        const txdName = activeCar.vehicle_name;

        // Fetch DFF and TXD bundle from regionApi
        const bundle = await regionApi.getModelPreview(modelName, txdName);
        if (isCancelled || !gtaRootRef.current) return;

        // Colors to tint
        const c1 = activeVariationRgb[0];
        const c2 = activeVariationRgb[1];
        const c3 = activeVariationRgb[2];
        const c4 = activeVariationRgb[3];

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
          vehicleColors: {
            color1: c1,
            color2: c2,
            color3: c3,
            color4: c4,
          },
        });

        // Center vehicle model locally at origin first
        built.root.position.set(0, 0, 0);
        built.root.updateMatrixWorld(true);
        const localBox = new THREE.Box3().setFromObject(built.root);
        if (!localBox.isEmpty()) {
          const localCenter = localBox.getCenter(new THREE.Vector3());
          built.root.position.sub(localCenter);
        }

        while (gtaRootRef.current.children.length > 0) {
          gtaRootRef.current.remove(gtaRootRef.current.children[0]);
        }
        for (const d of disposablesRef.current) {
          try {
            d.dispose();
          } catch {}
        }
        disposablesRef.current = built.disposables;
        gtaRootRef.current.add(built.root);

        // Adjust camera orbit radius to comfortably encompass vehicle
        gtaRootRef.current.updateMatrixWorld(true);
        const worldBox = new THREE.Box3().setFromObject(gtaRootRef.current);
        if (!worldBox.isEmpty()) {
          const size = worldBox.getSize(new THREE.Vector3());
          cameraOrbitRef.current.radius = Math.max(size.length() * 1.35, 3.5);
        }

        currentModelRef.current = activeCar.vehicle_name.toLowerCase();
        setIs3DLoaded(true);
      } catch (err) {
        console.warn(`Visualização 3D de ${activeCar.vehicle_name} não pôde ser carregada:`, err);
        setIs3DLoaded(false);
        currentModelRef.current = null;
      } finally {
        if (!isCancelled) setLoading3D(false);
      }
    };

    loadVehicle3D();
    return () => {
      isCancelled = true;
    };
  }, [activeCar?.vehicle_name, activeVariationRgb, sceneReady, is3DLoaded, updateCarMeshColors]);

  if (loading) {
    return (
      <div className="flex-1 flex flex-col items-center justify-center p-12 text-slate-400">
        <RefreshCw className="w-8 h-8 animate-spin text-amber-400 mb-4" />
        <p className="text-sm font-medium">Carregando catálogo de cores dos veículos (carcols.dat)...</p>
      </div>
    );
  }

  if (!fileData) {
    return (
      <div className="flex-1 flex flex-col items-center justify-center p-12 text-slate-400">
        <AlertTriangle className="w-10 h-10 text-amber-400 mb-3" />
        <p className="text-sm">Arquivo carcols.dat não encontrado ou vazio.</p>
      </div>
    );
  }

  return (
    <div className="flex-1 flex flex-col h-full bg-slate-950 text-slate-100 overflow-hidden select-none">
      {/* Top Application Bar */}
      <div className="h-14 border-b border-slate-800 bg-slate-900/80 px-4 flex items-center justify-between gap-3 shrink-0">
        <div className="flex items-center gap-3 min-w-0">
          <div className="w-9 h-9 rounded-lg bg-gradient-to-br from-amber-500/20 to-orange-600/30 border border-amber-500/30 flex items-center justify-center text-amber-400 shrink-0">
            <Car className="w-5 h-5" />
          </div>
          <div className="min-w-0">
            <div className="flex items-center gap-2">
              <h2 className="font-semibold text-sm text-slate-100 truncate">
                Cores & Pintura de Veículos
              </h2>
              <span className="text-xs px-2 py-0.5 rounded font-mono bg-amber-500/10 text-amber-300 border border-amber-500/20">
                carcols.dat
              </span>
              <button
                onClick={() => setPreferModLoader((prev) => !prev)}
                title="Alternar entre carregar versão do ModLoader ou original de data/"
                className={`text-xs px-2 py-0.5 rounded font-medium flex items-center gap-1 transition ${
                  fileData.loaded_from_modloader
                    ? "bg-emerald-500/10 text-emerald-300 border border-emerald-500/20 hover:bg-emerald-500/20"
                    : "bg-slate-800 text-slate-400 border border-slate-700 hover:text-slate-200"
                }`}
              >
                <FolderSync className="w-3 h-3" />
                {fileData.loaded_from_modloader ? "ModLoader Ativo" : "data/ original"}
              </button>
            </div>
            <p className="text-xs text-slate-400 truncate">
              {fileData.cars.length} Veículos • {fileData.colors.length} Cores na Paleta RGB
            </p>
          </div>
        </div>

        {/* Global Toolbar Buttons */}
        <div className="flex items-center gap-2 shrink-0">
          {/* View Tab Toggle */}
          <div className="flex items-center bg-slate-950 p-1 rounded-lg border border-slate-800">
            <button
              onClick={() => setActiveTab("vehicles")}
              className={`flex items-center gap-1.5 px-3 py-1.5 rounded-md text-xs font-medium transition-all ${
                activeTab === "vehicles"
                  ? "bg-amber-600 text-white shadow-sm"
                  : "text-slate-400 hover:text-slate-200"
              }`}
            >
              <Car className="w-3.5 h-3.5" />
              Veículos & Variações
            </button>
            <button
              onClick={() => setActiveTab("palette")}
              className={`flex items-center gap-1.5 px-3 py-1.5 rounded-md text-xs font-medium transition-all ${
                activeTab === "palette"
                  ? "bg-amber-600 text-white shadow-sm"
                  : "text-slate-400 hover:text-slate-200"
              }`}
            >
              <Palette className="w-3.5 h-3.5" />
              Paleta Global ({fileData.colors.length})
            </button>
          </div>

          <div className="h-5 w-px bg-slate-800" />

          {/* Undo */}
          <button
            onClick={handleUndo}
            disabled={!hasChanges}
            className="flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg border border-slate-800 bg-slate-900 hover:bg-slate-800 text-slate-300 disabled:opacity-40 text-xs transition"
            title="Desfazer alterações não salvas"
          >
            <RotateCcw className="w-3.5 h-3.5" />
            Desfazer
          </button>

          {/* Save Direct */}
          <button
            onClick={handleSaveDirect}
            disabled={saving || !hasChanges}
            className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg border border-amber-600/40 bg-amber-500/10 hover:bg-amber-500/20 text-amber-300 disabled:opacity-40 text-xs font-medium transition"
            title="Salvar diretamente em data/ com backup .bak automático"
          >
            <Save className="w-3.5 h-3.5" />
            Salvar no jogo
          </button>

          {/* Save ModLoader */}
          <button
            onClick={handleSaveModLoader}
            disabled={saving || !hasChanges}
            className="flex items-center gap-1.5 px-3.5 py-1.5 rounded-lg bg-emerald-600 hover:bg-emerald-500 text-white shadow-sm disabled:opacity-40 text-xs font-medium transition"
            title="Salvar isolado e seguro no ModLoader (gta-studio/data/carcols.dat)"
          >
            <FolderSync className="w-3.5 h-3.5" />
            Salvar no ModLoader
          </button>
        </div>
      </div>

      {/* Main Workspace Body */}
      {activeTab === "vehicles" ? (
        <div className="flex-1 flex overflow-hidden">
          {/* Left Sidebar: Vehicle List */}
          <div className="w-72 border-r border-slate-800 bg-slate-900/40 flex flex-col shrink-0">
            {/* Search Box */}
            <div className="p-3 border-b border-slate-800/80 space-y-2">
              <div className="relative">
                <Search className="w-4 h-4 text-slate-500 absolute left-2.5 top-2.5" />
                <input
                  type="text"
                  placeholder="Buscar veículo (ex: Infernus, Banshee)..."
                  value={searchVeh}
                  onChange={(e) => setSearchVeh(e.target.value)}
                  className="w-full bg-slate-950 border border-slate-800 rounded-lg pl-8 pr-3 py-1.5 text-xs text-slate-200 placeholder:text-slate-500 focus:outline-none focus:border-amber-500 transition"
                />
              </div>

              {/* Filter quad */}
              <div className="flex items-center justify-between text-[11px] text-slate-400">
                <span>{filteredCars.length} veículos listados</span>
                <label className="flex items-center gap-1.5 cursor-pointer hover:text-slate-200">
                  <input
                    type="checkbox"
                    checked={filterQuadOnly}
                    onChange={(e) => setFilterQuadOnly(e.target.checked)}
                    className="rounded border-slate-700 accent-amber-500"
                  />
                  <span>Apenas 4 cores (car4)</span>
                </label>
              </div>
            </div>

            {/* Vehicles List */}
            <div className="flex-1 overflow-y-auto p-2 space-y-1">
              {filteredCars.map((car) => {
                const isSelected =
                  car.vehicle_name.toLowerCase() === selectedVehicleName.toLowerCase();
                const firstVar = car.variations[0];
                const c1 = firstVar?.colors[0] !== undefined ? colorMap.get(firstVar.colors[0]) : undefined;
                const c2 = firstVar?.colors[1] !== undefined ? colorMap.get(firstVar.colors[1]) : undefined;
                const c3 = firstVar?.colors[2] !== undefined ? colorMap.get(firstVar.colors[2]) : undefined;
                const c4 = firstVar?.colors[3] !== undefined ? colorMap.get(firstVar.colors[3]) : undefined;
                const miniColors = c1 || c2 ? {
                  color1: c1 ? [c1.r, c1.g, c1.b] as [number, number, number] : undefined,
                  color2: c2 ? [c2.r, c2.g, c2.b] as [number, number, number] : undefined,
                  color3: c3 ? [c3.r, c3.g, c3.b] as [number, number, number] : undefined,
                  color4: c4 ? [c4.r, c4.g, c4.b] as [number, number, number] : undefined,
                } : undefined;

                return (
                  <button
                    key={car.vehicle_name}
                    onClick={() => {
                      setSelectedVehicleName(car.vehicle_name);
                      setSelectedVariationIndex(0);
                    }}
                    className={`w-full text-left p-2 rounded-lg border transition-all ${
                      isSelected
                        ? "bg-amber-950/40 border-amber-500/50 text-amber-100 shadow-sm"
                        : "bg-slate-900/30 border-slate-800/60 hover:bg-slate-800/50 text-slate-300"
                    }`}
                  >
                    <div className="flex items-center gap-2.5">
                      <VehicleMiniThumb
                        vehicleName={car.vehicle_name}
                        canRender3D={Boolean(catalog?.root_dir && img)}
                        colors={miniColors}
                      />
                      <div className="min-w-0 flex-1">
                        <div className="flex items-center justify-between">
                          <span className="font-semibold text-xs capitalize truncate">
                            {car.vehicle_name}
                          </span>
                          {car.is_quad && (
                            <span className="text-[10px] font-mono px-1 rounded bg-amber-500/20 text-amber-300 border border-amber-500/30">
                              car4
                            </span>
                          )}
                        </div>

                        <div className="flex items-center justify-between text-[10px] text-slate-400 mt-1">
                          <span>{car.variations.length} variações</span>

                          {/* Mini Swatches Preview of 1st variation */}
                          {firstVar && (
                            <div className="flex items-center gap-1">
                              {firstVar.colors.map((cId, idx) => {
                                const c = colorMap.get(cId);
                                const hex = c ? c.hex : "#888888";
                                return (
                                  <div
                                    key={idx}
                                    style={{ backgroundColor: hex }}
                                    className="w-2.5 h-2.5 rounded-full border border-black/40 shadow-xs"
                                    title={`Cor ${idx + 1}: #${cId} (${c?.name ?? ""})`}
                                  />
                                );
                              })}
                            </div>
                          )}
                        </div>
                      </div>
                    </div>
                  </button>
                );
              })}
            </div>
          </div>

          {/* Center / Right: 3D Vehicle Preview & Variation Color Controls */}
          {activeCar ? (
            <div className="flex-1 flex flex-col overflow-y-auto">
              {/* Vehicle Title & Overview Header */}
              <div className="p-4 bg-slate-900/50 border-b border-slate-800 flex items-center justify-between gap-4">
                <div className="flex items-center gap-3">
                  <div className="w-10 h-10 rounded-lg bg-amber-500/10 border border-amber-500/30 flex items-center justify-center text-amber-400">
                    <Car className="w-6 h-6" />
                  </div>
                  <div>
                    <div className="flex items-center gap-2">
                      <h1 className="text-base font-bold text-slate-100 capitalize">
                        {activeCar.vehicle_name}
                      </h1>
                      <span className="text-xs font-mono px-2 py-0.5 bg-slate-800 rounded text-slate-400 border border-slate-700">
                        {activeCar.is_quad ? "4 Cores (car4)" : "2 Cores Padrão (car)"}
                      </span>
                    </div>
                    <p className="text-xs text-slate-400 mt-0.5">
                      {activeCar.variations.length} combinações possíveis de pintura geradas aleatoriamente pelo jogo
                    </p>
                  </div>
                </div>

                <button
                  onClick={addVariation}
                  className="px-3 py-1.5 rounded-lg bg-amber-600 hover:bg-amber-500 text-white font-medium text-xs flex items-center gap-1.5 shadow-sm transition"
                >
                  <Plus className="w-3.5 h-3.5" /> Adicionar Variação de Cor
                </button>
              </div>

              {/* 3D Real-Time Vehicle Preview Area */}
              <div className="relative h-72 bg-gradient-to-b from-slate-950 via-slate-900/40 to-slate-950 border-b border-slate-800 flex items-center justify-center overflow-hidden">
                <div
                  ref={canvasContainerRef}
                  onMouseDown={handleMouseDown}
                  onMouseMove={handleMouseMove}
                  onMouseUp={handleMouseUp}
                  onMouseLeave={handleMouseUp}
                  onWheel={handleWheel}
                  className="w-full h-full cursor-grab active:cursor-grabbing"
                  title="Arraste com o botão esquerdo para girar o veículo 3D; use a roda do mouse para zoom"
                />

                {loading3D && (
                  <div className="absolute inset-0 bg-slate-950/60 backdrop-blur-xs flex items-center justify-center gap-2 text-xs text-amber-300">
                    <RefreshCw className="w-4 h-4 animate-spin" />
                    <span>Renderizando modelo 3D do veículo...</span>
                  </div>
                )}

                {!is3DLoaded && !loading3D && (
                  <div className="absolute bottom-3 left-3 bg-slate-900/80 border border-slate-800 px-3 py-1.5 rounded-lg text-[11px] text-slate-400 flex items-center gap-1.5">
                    <AlertTriangle className="w-3.5 h-3.5 text-amber-400" />
                    <span>Prévia 3D não disponível para este modelo (verifique gta3.img)</span>
                  </div>
                )}

                {/* 3D Instructions Badge */}
                <div className="absolute bottom-3 right-3 bg-slate-900/70 border border-slate-800/80 px-2.5 py-1 rounded-md text-[10px] text-slate-400 pointer-events-none">
                  Girar: clique & arraste • Zoom: scroll
                </div>
              </div>

              {/* Selected Variation Editor & Swatch Chooser */}
              <div className="p-4 space-y-6">
                {/* Variations Tabs */}
                <div>
                  <div className="flex items-center justify-between mb-2">
                    <h3 className="text-xs font-semibold uppercase tracking-wider text-slate-300 flex items-center gap-1.5">
                      <Layers className="w-4 h-4 text-amber-400" />
                      Variações de Cores ({activeCar.variations.length})
                    </h3>
                    <span className="text-[11px] text-slate-500">
                      Clique em uma variação para visualizá-la e personalizá-la no carro 3D
                    </span>
                  </div>

                  {/* Variation Cards Grid */}
                  <div className="grid grid-cols-4 gap-2.5">
                    {activeCar.variations.map((v, vIdx) => {
                      const isSelectedVar = vIdx === selectedVariationIndex;
                      return (
                        <div
                          key={vIdx}
                          onClick={() => setSelectedVariationIndex(vIdx)}
                          className={`p-2.5 rounded-lg border transition-all cursor-pointer relative group flex flex-col justify-between gap-2 ${
                            isSelectedVar
                              ? "bg-amber-950/40 border-amber-500 ring-2 ring-amber-500/20 shadow-md"
                              : "bg-slate-900/40 border-slate-800 hover:border-slate-700"
                          }`}
                        >
                          <div className="flex items-center justify-between">
                            <span className="text-xs font-semibold text-slate-200">
                              Variação #{vIdx + 1}
                            </span>
                            {activeCar.variations.length > 1 && (
                              <button
                                onClick={(e) => {
                                  e.stopPropagation();
                                  removeVariation(vIdx);
                                }}
                                className="text-slate-500 hover:text-red-400 p-0.5 opacity-0 group-hover:opacity-100 transition"
                                title="Excluir esta variação"
                              >
                                <Trash2 className="w-3 h-3" />
                              </button>
                            )}
                          </div>

                          {/* Swatches Bar */}
                          <div className="flex items-center gap-1.5">
                            {v.colors.map((cId, slotIdx) => {
                              const c = colorMap.get(cId);
                              const hex = c ? c.hex : "#888888";
                              const isSlotActive = isSelectedVar && slotIdx === activeColorSlot;
                              return (
                                <div
                                  key={slotIdx}
                                  onClick={(e) => {
                                    e.stopPropagation();
                                    setSelectedVariationIndex(vIdx);
                                    setActiveColorSlot(slotIdx);
                                  }}
                                  style={{ backgroundColor: hex }}
                                  className={`flex-1 h-6 rounded border transition-all ${
                                    isSlotActive
                                      ? "ring-2 ring-white border-white scale-105 shadow-sm"
                                      : "border-black/50 hover:scale-102"
                                  }`}
                                  title={`Cor ${slotIdx + 1}: #${cId} (${c?.name ?? ""})`}
                                />
                              );
                            })}
                          </div>
                        </div>
                      );
                    })}
                  </div>
                </div>

                {/* Active Color Slot Inspector & Seletor de Cor */}
                {activeVariation && (
                  <div className="p-4 rounded-xl bg-slate-900/60 border border-slate-800 space-y-4">
                    <div className="flex items-center justify-between border-b border-slate-800 pb-3">
                      <div>
                        <h4 className="text-sm font-semibold text-slate-100 flex items-center gap-2">
                          <Paintbrush className="w-4 h-4 text-amber-400" />
                          Personalizar Cor da Variação #{selectedVariationIndex + 1}
                        </h4>
                        <p className="text-xs text-slate-400 mt-0.5">
                          Selecione o slot de pintura (Cor 1, 2, 3 ou 4) e escolha uma cor da paleta ou use o seletor visual
                        </p>
                      </div>

                      {/* Slot Selector Buttons */}
                      <div className="flex items-center gap-1.5 bg-slate-950 p-1 rounded-lg border border-slate-800">
                        {activeVariation.colors.map((cId, slotIdx) => {
                          const isSlotActive = slotIdx === activeColorSlot;
                          const c = colorMap.get(cId);
                          const hex = c ? c.hex : "#888888";
                          const slotLabel =
                            slotIdx === 0
                              ? "Cor 1 (Primária)"
                              : slotIdx === 1
                              ? "Cor 2 (Secundária)"
                              : slotIdx === 2
                              ? "Cor 3 (Terciária)"
                              : "Cor 4 (Quaternária)";

                          return (
                            <button
                              key={slotIdx}
                              onClick={() => setActiveColorSlot(slotIdx)}
                              className={`flex items-center gap-1.5 px-3 py-1.5 rounded-md text-xs font-medium transition ${
                                isSlotActive
                                  ? "bg-amber-600 text-white shadow-sm"
                                  : "text-slate-400 hover:text-slate-200"
                              }`}
                            >
                              <span
                                style={{ backgroundColor: hex }}
                                className="w-3 h-3 rounded-full border border-black/40 inline-block"
                              />
                              {slotLabel}
                            </button>
                          );
                        })}
                      </div>
                    </div>

                    {/* Color Swatch Details & Color Picker Controls */}
                    {(() => {
                      const currentColorId = activeVariation.colors[activeColorSlot];
                      const currentColor = colorMap.get(currentColorId);

                      return (
                        <div className="flex items-center justify-between gap-6">
                          {/* Active Color Info Card */}
                          <div className="flex items-center gap-3">
                            <div
                              style={{ backgroundColor: currentColor?.hex ?? "#888888" }}
                              className="w-14 h-14 rounded-xl border-2 border-slate-700 shadow-md shrink-0 flex items-center justify-center"
                            />
                            <div>
                              <div className="flex items-center gap-2">
                                <span className="font-bold text-sm text-slate-100">
                                  {currentColor?.name ?? `Cor #${currentColorId}`}
                                </span>
                                <span className="font-mono text-xs px-2 py-0.5 rounded bg-slate-800 text-amber-300 border border-slate-700 font-semibold">
                                  #{currentColorId}
                                </span>
                              </div>
                              <p className="font-mono text-xs text-slate-400 mt-0.5">
                                Hex: {currentColor?.hex} • RGB({currentColor?.r}, {currentColor?.g}, {currentColor?.b})
                              </p>
                              {currentColor?.radio_voice && (
                                <p className="text-[11px] text-slate-500">
                                  Voz de rádio da polícia: "{currentColor.radio_voice}"
                                </p>
                              )}
                            </div>
                          </div>

                          {/* Live Visual Color Picker (HTML5 + Hex) */}
                          <div className="flex items-center gap-3 bg-slate-950 p-2.5 rounded-lg border border-slate-800">
                            <span className="text-xs text-slate-400">Seletor de Cor:</span>
                            <input
                              type="color"
                              value={customHex}
                              onChange={(e) => {
                                const hex = e.target.value.toUpperCase();
                                setCustomHex(hex);
                                // If current color is being edited, update its RGB
                                if (currentColor) {
                                  updatePaletteColorRgb(currentColor.id, hex);
                                  // Update 3D car mesh colors immediately
                                  if (gtaRootRef.current) {
                                    const cleanHex = hex.replace("#", "");
                                    const r = parseInt(cleanHex.substring(0, 2), 16) || 255;
                                    const g = parseInt(cleanHex.substring(2, 4), 16) || 255;
                                    const b = parseInt(cleanHex.substring(4, 6), 16) || 255;
                                    const slot1Based = activeColorSlot + 1;
                                    gtaRootRef.current.traverse((obj) => {
                                      if (
                                        (obj as THREE.Mesh).isMesh &&
                                        obj.userData?.carColorSlot === slot1Based
                                      ) {
                                        const mesh = obj as THREE.Mesh;
                                        const mat = mesh.material as THREE.MeshStandardMaterial;
                                        if (mat && mat.color) {
                                          mat.color.setRGB(r / 255, g / 255, b / 255);
                                        }
                                      }
                                    });
                                  }
                                }
                              }}
                              className="w-9 h-9 rounded cursor-pointer border-0 bg-transparent"
                            />
                            <input
                              type="text"
                              value={customHex}
                              onChange={(e) => {
                                const hex = e.target.value.toUpperCase();
                                setCustomHex(hex);
                                if (currentColor && hex.length === 7) {
                                  updatePaletteColorRgb(currentColor.id, hex);
                                }
                              }}
                              className="w-20 bg-slate-900 border border-slate-800 rounded px-2 py-1 text-center font-mono text-xs text-slate-200 uppercase focus:outline-none focus:border-amber-500"
                            />
                            <button
                              onClick={addNewColorToPalette}
                              className="px-2.5 py-1 text-xs rounded bg-amber-500/10 hover:bg-amber-500/20 text-amber-300 border border-amber-500/30 transition flex items-center gap-1"
                              title="Salvar este valor RGB como uma nova cor no fim da paleta e atribuir ao carro"
                            >
                              <Plus className="w-3 h-3" /> Salvar Nova Cor
                            </button>
                          </div>
                        </div>
                      );
                    })()}

                    {/* Quick Palette Swatch Grid to pick with 1 click */}
                    <div className="pt-2 border-t border-slate-800">
                      <div className="flex items-center justify-between mb-2">
                        <span className="text-xs font-semibold text-slate-300">
                          Escolher da Paleta Oficial ({fileData.colors.length} cores disponíveis):
                        </span>
                        <span className="text-[11px] text-slate-500">
                          Clique em qualquer cor para aplicar ao slot ativo
                        </span>
                      </div>

                      <div className="max-h-44 overflow-y-auto p-1 grid grid-cols-16 gap-1 bg-slate-950/80 rounded-lg border border-slate-800/80">
                        {fileData.colors.map((c) => {
                          const isCurrentActive =
                            activeVariation.colors[activeColorSlot] === c.id;
                          return (
                            <button
                              key={c.id}
                              onClick={() => assignColorToActiveSlot(c.id)}
                              style={{ backgroundColor: c.hex }}
                              className={`h-7 rounded transition-all relative group flex items-center justify-center ${
                                isCurrentActive
                                  ? "ring-2 ring-amber-400 scale-110 z-10 shadow-sm"
                                  : "hover:scale-115 hover:z-10 hover:shadow-xs border border-black/30"
                              }`}
                              title={`#${c.id} ${c.name} (${c.hex})`}
                            >
                              {isCurrentActive && (
                                <Check className="w-3.5 h-3.5 text-white drop-shadow-md" />
                              )}
                            </button>
                          );
                        })}
                      </div>
                    </div>
                  </div>
                )}
              </div>
            </div>
          ) : (
            <div className="flex-1 flex flex-col items-center justify-center text-slate-400">
              <p className="text-sm">Selecione um veículo na barra lateral para editar suas cores.</p>
            </div>
          )}
        </div>
      ) : (
        /* Global Palette Manager View */
        <div className="flex-1 flex flex-col overflow-y-auto p-4 space-y-4">
          <div className="flex items-center justify-between border-b border-slate-800 pb-3">
            <div>
              <h2 className="text-sm font-bold text-slate-100 flex items-center gap-2">
                <Palette className="w-4 h-4 text-amber-400" />
                Paleta Global de Cores ({fileData.colors.length} Cores)
              </h2>
              <p className="text-xs text-slate-400 mt-0.5">
                Todas as cores definidas na seção <code>col</code> de <code>carcols.dat</code>. Você pode alterar valores RGB, nomes descritivos e tags de voz de rádio da polícia.
              </p>
            </div>

            <div className="flex items-center gap-3">
              <div className="relative">
                <Search className="w-4 h-4 text-slate-500 absolute left-2.5 top-2.5" />
                <input
                  type="text"
                  placeholder="Filtrar por nome, voz, #ID ou Hex..."
                  value={searchPalette}
                  onChange={(e) => setSearchPalette(e.target.value)}
                  className="bg-slate-900 border border-slate-800 rounded-lg pl-8 pr-3 py-1.5 text-xs text-slate-200 placeholder:text-slate-500 focus:outline-none focus:border-amber-500 w-64"
                />
              </div>

              <button
                onClick={addNewColorToPalette}
                className="px-3 py-1.5 rounded-lg bg-amber-600 hover:bg-amber-500 text-white font-medium text-xs flex items-center gap-1.5 shadow-sm transition"
              >
                <Plus className="w-3.5 h-3.5" /> Adicionar Cor à Paleta
              </button>
            </div>
          </div>

          {/* Palette Grid */}
          <div className="grid grid-cols-4 gap-3">
            {filteredPalette.map((c) => (
              <div
                key={c.id}
                className="p-3 rounded-xl bg-slate-900/60 border border-slate-800/80 flex items-center gap-3 group hover:border-slate-700 transition"
              >
                <div
                  style={{ backgroundColor: c.hex }}
                  className="w-12 h-12 rounded-lg border border-slate-700 shadow-xs shrink-0 flex items-center justify-center relative"
                >
                  <input
                    type="color"
                    value={c.hex}
                    onChange={(e) => updatePaletteColorRgb(c.id, e.target.value)}
                    className="absolute inset-0 opacity-0 cursor-pointer w-full h-full"
                    title="Clique para abrir seletor de cor"
                  />
                </div>

                <div className="min-w-0 flex-1 space-y-1">
                  <div className="flex items-center justify-between">
                    <span className="font-mono text-xs font-bold text-amber-300">
                      #{c.id}
                    </span>
                    <input
                      type="text"
                      value={c.hex}
                      onChange={(e) => updatePaletteColorRgb(c.id, e.target.value)}
                      className="font-mono text-[11px] bg-slate-950 border border-slate-800 rounded px-1.5 py-0.5 text-slate-200 w-18 text-center"
                    />
                  </div>

                  <input
                    type="text"
                    value={c.name}
                    onChange={(e) => {
                      const val = e.target.value;
                      setFileData((prev) => {
                        if (!prev) return null;
                        const newCols = prev.colors.map((item) =>
                          item.id === c.id ? { ...item, name: val } : item
                        );
                        return { ...prev, colors: newCols };
                      });
                    }}
                    placeholder="Nome da cor..."
                    className="w-full bg-transparent border-b border-slate-800 focus:border-amber-500 text-xs text-slate-200 outline-none pb-0.5"
                  />

                  <div className="flex items-center gap-1.5 text-[10px] text-slate-500">
                    <span>Voz:</span>
                    <input
                      type="text"
                      value={c.radio_voice}
                      onChange={(e) => {
                        const val = e.target.value;
                        setFileData((prev) => {
                          if (!prev) return null;
                          const newCols = prev.colors.map((item) =>
                            item.id === c.id ? { ...item, radio_voice: val } : item
                          );
                          return { ...prev, colors: newCols };
                        });
                      }}
                      placeholder="tag de rádio..."
                      className="flex-1 bg-transparent border-b border-slate-800/60 focus:border-amber-500 text-[10px] text-slate-400 outline-none"
                    />
                  </div>
                </div>
              </div>
            ))}
          </div>
        </div>
      )}
    </div>
  );
};
