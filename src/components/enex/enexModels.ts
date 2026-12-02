import * as THREE from "three";
import { regionApi } from "../../api/regionApi";
import { buildDffSceneGraph } from "../../utils/threeBuilders";

type Disposable = { dispose: () => void };

const BUILD_OPTS = {
  lightingMode: "studio" as const,
  nightBlend: 0.85,
  wireframe: false,
  backfaceCulling: false,
  show2dfx: false,
  hiddenAtomics: new Set<number>(),
};

/** CJ's default look: body parts from models/player.img (same set as the savegame wardrobe). */
const CJ_PARTS: Array<[string, string]> = [
  ["torso", "player_torso"],
  ["head", "player_face"],
  ["hands", "hands"],
  ["legs", "player_legs"],
  ["feet", "feet"],
];

/**
 * CJ model in GTA space (Z up), feet at z = 0, facing +Y (GTA heading 0).
 * `opacity` < 1 draws him faded. Null when player.img parts cannot be loaded.
 */
export async function loadCjModel(opacity: number): Promise<{ group: THREE.Group; dispose: () => void } | null> {
  const results = await Promise.all(
    CJ_PARTS.map(([dff, txd]) => regionApi.getModelPreview(dff, txd).catch(() => null)),
  );
  const disposables: Disposable[] = [];
  const body = new THREE.Group();
  for (const b of results) {
    if (!b?.clump) continue;
    const built = buildDffSceneGraph(b.clump, b.textures, BUILD_OPTS);
    disposables.push(...built.disposables);
    body.add(built.root);
  }
  if (body.children.length === 0) return null;
  const mats: THREE.Material[] = [];
  body.traverse((o) => {
    const mesh = o as THREE.Mesh;
    if (!mesh.isMesh) return;
    const fade = (m: THREE.Material) => {
      const c = m.clone();
      c.transparent = opacity < 1;
      c.opacity = opacity;
      c.depthWrite = opacity >= 1;
      mats.push(c);
      return c;
    };
    mesh.material = Array.isArray(mesh.material) ? mesh.material.map(fade) : fade(mesh.material);
    mesh.renderOrder = 20;
  });
  // Ped DFFs come out Y-up (see the wardrobe viewer): stand them up in Z-up space, front to +Y.
  const holder = new THREE.Group();
  holder.add(body);
  body.updateMatrixWorld(true);
  const box0 = new THREE.Box3().setFromObject(body);
  const size0 = box0.getSize(new THREE.Vector3());
  if (size0.y > size0.z) {
    body.rotation.x = Math.PI / 2;
    body.rotation.y = Math.PI; // Y-up ped faces +Z; after standing up that is -Y, so turn around
  }
  holder.updateMatrixWorld(true);
  const box = new THREE.Box3().setFromObject(holder);
  const c = box.getCenter(new THREE.Vector3());
  body.position.set(-c.x, -c.y, -box.min.z);
  return {
    group: holder,
    dispose: () => {
      for (const d of disposables) d.dispose();
      for (const m of mats) m.dispose();
    },
  };
}

let markerCache: { path: string; proto: Promise<THREE.Group | null> } | null = null;

/**
 * The game's 3D marker model (models/generic/arrow.dff), shared by every ENEX. Its own materials are
 * replaced by the caller's colour. Null when the file cannot be read.
 */
export function loadMarkerProto(path: string): Promise<THREE.Group | null> {
  if (markerCache?.path === path) return markerCache.proto;
  const proto = regionApi
    .getModelPreviewHd({ modelName: "arrow", txdName: "arrow", dffFilePath: path })
    .then((b) => {
      if (!b?.clump) return null;
      const built = buildDffSceneGraph(b.clump, b.textures, BUILD_OPTS);
      return built.root;
    })
    .catch(() => null);
  markerCache = { path, proto };
  return proto;
}
