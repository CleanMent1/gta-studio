import { useEffect, useRef, useState } from "react";
import * as THREE from "three";
import { OrbitControls } from "three/examples/jsm/controls/OrbitControls.js";
import { Loader2, X } from "lucide-react";
import { enexApi, type EnexEntry } from "../../api/enexApi";
import { regionApi } from "../../api/regionApi";
import { buildDffSceneGraph } from "../../utils/threeBuilders";
import { loadCjModel } from "./enexModels";

const RADIUS = 80;

/** Fallback when CJ's player.img parts cannot be loaded: a translucent figure, feet at the origin, facing +Y. */
function makeGhostPlayer(): { group: THREE.Group; dispose: () => void } {
  const group = new THREE.Group();
  const mat = new THREE.MeshStandardMaterial({
    color: 0x7dd3fc,
    emissive: 0x38bdf8,
    emissiveIntensity: 0.5,
    transparent: true,
    opacity: 0.5,
    depthWrite: false,
  });
  const geos: THREE.BufferGeometry[] = [];
  const part = (g: THREE.BufferGeometry, x: number, y: number, z: number, rx = 0) => {
    geos.push(g);
    const m = new THREE.Mesh(g, mat);
    m.position.set(x, y, z);
    m.rotation.x = rx;
    m.renderOrder = 20;
    group.add(m);
  };
  // Capsules are built along Y; rotate them upright (Z is up in GTA space).
  const up = Math.PI / 2;
  part(new THREE.CapsuleGeometry(0.09, 0.7, 4, 8), -0.11, 0, 0.45, up); // legs
  part(new THREE.CapsuleGeometry(0.09, 0.7, 4, 8), 0.11, 0, 0.45, up);
  part(new THREE.CapsuleGeometry(0.2, 0.45, 4, 10), 0, 0, 1.15, up); // torso
  part(new THREE.CapsuleGeometry(0.06, 0.55, 4, 8), -0.3, 0, 1.15, up); // arms
  part(new THREE.CapsuleGeometry(0.06, 0.55, 4, 8), 0.3, 0, 1.15, up);
  part(new THREE.SphereGeometry(0.13, 12, 10), 0, 0.02, 1.68); // head
  part(new THREE.ConeGeometry(0.05, 0.12, 8), 0, 0.15, 1.68); // nose (cone points +Y, the front): shows the front
  return {
    group,
    dispose: () => {
      for (const g of geos) g.dispose();
      mat.dispose();
    },
  };
}

interface Props {
  /** Marker the player arrives at (its exit point and interior). */
  target: EnexEntry;
  /** Marker used to get there, for the title. */
  from: EnexEntry | null;
  onClose: () => void;
}

/** Popup: renders the area around where an ENEX puts the player, with a ghost of the player. */
export function EnexExitPreview({ target, from, onClose }: Props) {
  const hostRef = useRef<HTMLDivElement | null>(null);
  const [status, setStatus] = useState<string | null>("Carregando objetos da região...");
  const [counts, setCounts] = useState<{ shown: number; missing: number } | null>(null);

  useEffect(() => {
    const host = hostRef.current;
    if (!host) return;
    const renderer = new THREE.WebGLRenderer({ antialias: true });
    renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
    renderer.setSize(host.clientWidth, host.clientHeight);
    renderer.outputColorSpace = THREE.SRGBColorSpace;
    host.appendChild(renderer.domElement);

    const scene = new THREE.Scene();
    const inside = target.interior !== 0;
    scene.background = new THREE.Color(inside ? 0x0b0d12 : 0x9ccaec);
    scene.add(new THREE.HemisphereLight(0xffffff, 0x444444, 1.1));
    const sun = new THREE.DirectionalLight(0xfff6e5, 1.1);
    sun.position.set(30, 60, 20);
    scene.add(sun);

    // GTA Z-up world, shifted so the exit point is the origin (keeps float precision).
    const [ox, oy, oz] = target.exit_pos;
    const world = new THREE.Group();
    world.rotation.x = -Math.PI / 2;
    scene.add(world);
    const local = (p: [number, number, number]) => new THREE.Vector3(p[0] - ox, p[1] - oy, p[2] - oz);

    const camera = new THREE.PerspectiveCamera(55, host.clientWidth / Math.max(1, host.clientHeight), 0.1, 2000);
    // In front of the player, a bit to the side and above: the player always spawns facing open space
    // (behind them is usually the door/wall they came through).
    const r = (target.exit_angle * Math.PI) / 180;
    const fwd = [-Math.sin(r), Math.cos(r)] as const;
    const right = [fwd[1], -fwd[0]] as const;
    const cam = new THREE.Vector3(fwd[0] * 3 + right[0] * 1.4, fwd[1] * 3 + right[1] * 1.4, 1.4); // GTA space
    camera.position.set(cam.x, cam.z, -cam.y);
    const controls = new OrbitControls(camera, renderer.domElement);
    controls.target.set(0, 0, 0);
    controls.enablePan = false;
    controls.update();

    const disposables: Array<{ dispose: () => void }> = [];
    // Read by async loads that start before `cancelled` is declared below.
    const cancelledRef = { cancelled: false };

    // Player ghost: the exit point is about the ped's centre; feet ~1 m lower.
    const player = new THREE.Group();
    player.position.set(0, 0, -1);
    player.rotation.z = r;
    world.add(player);
    const facing = new THREE.ArrowHelper(new THREE.Vector3(0, 1, 0), new THREE.Vector3(0, 0, 0.05), 1.6, 0xfbbf24, 0.4, 0.25);
    player.add(facing);
    disposables.push(facing);
    // CJ from player.img, faded; a simple figure if his parts cannot be loaded.
    void loadCjModel(0.6).then((cj) => {
      const model = cj ?? makeGhostPlayer();
      if (cancelledRef.cancelled) {
        model.dispose();
        return;
      }
      player.add(model.group);
      disposables.push(model);
    });

    // Entrance area of the marker itself.
    const ringGeo = new THREE.CylinderGeometry(1, 1, 0.15, 32, 1, true);
    const ringMat = new THREE.MeshBasicMaterial({ color: 0xfacc15, transparent: true, opacity: 0.45, side: THREE.DoubleSide });
    const ring = new THREE.Mesh(ringGeo, ringMat);
    ring.rotation.x = Math.PI / 2;
    ring.scale.set(Math.max(0.3, target.size[0] / 2), 1, Math.max(0.3, target.size[1] / 2));
    ring.position.copy(local(target.enter_pos));
    ring.position.z -= 0.9; // marker height is about the ped's centre; draw the ring on the floor
    world.add(ring);
    disposables.push(ringGeo, ringMat);

    let cancelled = false;
    cancelledRef.cancelled = false;
    let raf = 0;
    const loop = () => {
      raf = requestAnimationFrame(loop);
      controls.update();
      renderer.render(scene, camera);
    };
    loop();

    const resize = new ResizeObserver(() => {
      const w = host.clientWidth;
      const h = host.clientHeight;
      if (w > 0 && h > 0) {
        renderer.setSize(w, h);
        camera.aspect = w / h;
        camera.updateProjectionMatrix();
      }
    });
    resize.observe(host);

    (async () => {
      try {
        const all = await enexApi.regionInstances(target.exit_pos, RADIUS);
        if (cancelled) return;
        // Inside an interior only that interior's objects show; outside, the open world.
        const list = all.filter((i) => (inside ? i.interior === target.interior : i.interior === 0 || i.interior === 13));
        const byModel = new Map<string, typeof list>();
        for (const i of list) {
          const k = `${i.model_name.toLowerCase()}|${(i.txd_name || i.model_name).toLowerCase()}`;
          byModel.set(k, [...(byModel.get(k) ?? []), i]);
        }
        let done = 0;
        let missing = 0;
        let shown = 0;
        const keys = [...byModel.keys()];
        const next = async (): Promise<void> => {
          const k = keys.shift();
          if (!k || cancelled) return;
          const [m, t] = k.split("|") as [string, string];
          try {
            const bundle = await regionApi.getModelPreview(m, t);
            if (cancelled) return;
            const built = buildDffSceneGraph(bundle.clump, bundle.textures, {
              lightingMode: "studio",
              nightBlend: 0.85,
              wireframe: false,
              // Walls seen from behind disappear, so the camera can look into rooms from outside.
              backfaceCulling: true,
              show2dfx: false,
              hiddenAtomics: new Set(),
            });
            disposables.push(...built.disposables);
            for (const inst of byModel.get(k) ?? []) {
              const o = built.root.clone(true);
              o.position.copy(local(inst.pos));
              o.quaternion.set(-inst.rot[0], -inst.rot[1], -inst.rot[2], inst.rot[3]).normalize();
              world.add(o);
              shown++;
            }
          } catch {
            missing += byModel.get(k)?.length ?? 0;
          }
          done++;
          setStatus(`Carregando modelos ${done}/${byModel.size}...`);
          return next();
        };
        await Promise.all(Array.from({ length: 6 }, next));
        if (cancelled) return;
        setCounts({ shown, missing });
        setStatus(list.length === 0 ? "Nenhum objeto do mapa perto deste ponto." : null);
      } catch (e) {
        if (!cancelled) setStatus(`Falha ao carregar a região: ${String(e)}`);
      }
    })();

    return () => {
      cancelled = true;
      cancelledRef.cancelled = true;
      cancelAnimationFrame(raf);
      resize.disconnect();
      controls.dispose();
      for (const d of disposables) d.dispose();
      renderer.dispose();
      renderer.domElement.remove();
    };
  }, [target]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);

  return (
    <div className="fixed inset-0 z-50 bg-black/70 flex items-center justify-center p-4" onClick={onClose}>
      <div
        className="relative w-full max-w-5xl h-[80vh] rounded-xl border border-zinc-700 bg-zinc-950 overflow-hidden flex flex-col"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="flex items-center gap-2 px-3 py-2 border-b border-zinc-800 text-xs">
          <span className="font-semibold text-amber-300">Onde o jogador sai</span>
          <span className="text-zinc-400 truncate">
            {from ? `${from.name} → ` : ""}
            {target.name} · Interior {target.interior} · {target.exit_pos.map((v) => v.toFixed(2)).join(", ")} ·{" "}
            {target.exit_angle}°
          </span>
          <button type="button" onClick={onClose} className="ml-auto p-1 rounded hover:bg-zinc-800 text-zinc-400" title="Fechar">
            <X className="w-4 h-4" />
          </button>
        </div>
        <div ref={hostRef} className="relative flex-1 min-h-0" />
        <div className="px-3 py-1.5 border-t border-zinc-800 text-[10px] text-zinc-500 flex flex-wrap gap-x-4">
          <span>CJ esmaecido: posição e direção de saída (seta amarela = para onde ele olha).</span>
          <span>Anel amarelo: área do marcador.</span>
          <span>Arraste para girar a câmera em volta do ponto · Scroll para zoom.</span>
          {counts && <span>{`${counts.shown} objetos num raio de ${RADIUS} m`}</span>}
          {counts && counts.missing > 0 && <span>{`${counts.missing} sem modelo encontrado`}</span>}
        </div>
        {status && (
          <div className="absolute inset-x-0 top-12 flex justify-center pointer-events-none">
            <span className="flex items-center gap-2 rounded bg-zinc-900/90 border border-zinc-700 px-3 py-1.5 text-xs text-zinc-300">
              {status.startsWith("Carregando") && <Loader2 className="w-3.5 h-3.5 animate-spin text-amber-400" />}
              {status}
            </span>
          </div>
        )}
      </div>
    </div>
  );
}
