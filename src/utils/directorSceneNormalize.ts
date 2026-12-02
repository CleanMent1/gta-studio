import type { GameIfpEntry } from "../types/catalog";
import type {
  ActorAnimKey,
  DirectorActor,
  DirectorIfpRef,
  DirectorSceneProject,
} from "../types/director";

/** What the normalizer changed or could not resolve, for the user/agent to see. */
export interface SceneNormalizeReport {
  fixes: string[];
  problems: string[];
}

function ifpRefFromEntry(e: GameIfpEntry): DirectorIfpRef {
  return { name: e.name, filePath: e.file_path, imgPath: e.img_path, entryName: e.entry_name };
}

function hasLocation(ref: DirectorIfpRef | null | undefined): boolean {
  return Boolean(ref && (ref.filePath || (ref.imgPath && ref.entryName)));
}

/**
 * Resolve an IFP reference against the game catalog. Accepts `ifpName` shorthand or an `ifpRef`
 * that has only a name (scenes written by hand or by agents), and keeps a complete `ifpRef` as is.
 */
function resolveIfp(
  name: string | undefined,
  ref: DirectorIfpRef | null | undefined,
  entries: GameIfpEntry[],
  where: string,
  report: SceneNormalizeReport
): DirectorIfpRef | null | undefined {
  if (hasLocation(ref)) return ref;
  const wanted = (name ?? ref?.name ?? "").trim();
  if (!wanted) return ref;
  const lower = wanted.toLowerCase();
  const withExt = lower.endsWith(".ifp") ? lower : `${lower}.ifp`;
  const hit = entries.find((e) => e.name.toLowerCase() === withExt || e.name.toLowerCase() === lower);
  if (hit) {
    report.fixes.push(`${where}: '${wanted}' resolvido no catálogo do jogo`);
    return ifpRefFromEntry(hit);
  }
  report.problems.push(
    entries.length === 0
      ? `${where}: '${wanted}' não pôde ser resolvido (abra a pasta do GTA para carregar o catálogo de animações)`
      : `${where}: '${wanted}' não existe no catálogo de .ifp desta instalação; a animação não vai tocar`
  );
  return ref ?? { name: wanted, filePath: null, imgPath: null, entryName: null };
}

const CJ_MODELS = new Set(["cj", "player", "carl"]);

/** Fill fields the viewport reads unconditionally and resolve IFP shorthand on one actor. */
export function normalizeDirectorActor(
  raw: DirectorActor,
  entries: GameIfpEntry[],
  report: SceneNormalizeReport
): DirectorActor {
  const a = { ...raw } as DirectorActor & { ifpName?: string };
  const where = `ator '${a.id}'`;
  if (typeof a.name !== "string") a.name = a.id;
  if (typeof a.modelName !== "string") a.modelName = "";
  if (typeof a.txdName !== "string" || !a.txdName) {
    const model = a.modelName.trim();
    a.txdName = CJ_MODELS.has(model.toLowerCase()) ? "player_torso" : model;
    if (model) report.fixes.push(`${where}: txdName ausente, usando '${a.txdName}'`);
  }
  if (typeof a.visible !== "boolean") a.visible = true;
  // Attached actors take their transform from the target, but the viewport still reads `pos`.
  if (!Array.isArray(a.pos) || a.pos.length !== 3) {
    a.pos = [0, 0, 0];
    if (!a.attachment) report.problems.push(`${where}: sem pos; colocado em [0, 0, 0]`);
  }
  a.rotX = a.rotX ?? 0;
  a.rotY = a.rotY ?? 0;
  a.rotZ = a.rotZ ?? 0;
  a.scale = a.scale ?? 1;
  a.animSpeed = a.animSpeed ?? 1;
  a.animLoop = a.animLoop ?? true;
  a.animStartTime = a.animStartTime ?? 0;
  a.rootLock = a.rootLock ?? true;
  a.keyframes = Array.isArray(a.keyframes)
    ? a.keyframes.map((k, i) => ({
        ...k,
        id: k.id ?? `${a.id}_kf${i}`,
        rotX: k.rotX ?? a.rotX,
        rotY: k.rotY ?? a.rotY,
        rotZ: k.rotZ ?? a.rotZ,
        scale: k.scale ?? a.scale,
      }))
    : [];
  if (a.kind === "ped") {
    const resolved = resolveIfp(a.ifpName, a.ifpRef, entries, where, report);
    if (resolved !== undefined) a.ifpRef = resolved;
    if (Array.isArray(a.animTrack)) {
      a.animTrack = a.animTrack.map((k: ActorAnimKey & { ifpName?: string }, i) => {
        if (!k.ifpName && !k.ifpRef) return k;
        const r = resolveIfp(k.ifpName, k.ifpRef, entries, `${where} animTrack[${i}]`, report);
        const { ifpName: _drop, ...rest } = k;
        return { ...rest, ifpRef: r ?? null };
      });
    }
  }
  if (a.kind === "effect") migrateLegacyEffect(a, where, report);
  delete a.ifpName;
  return a;
}

/** Former synthetic Director effects → closest official `effects.fxp` system (null = none). */
const LEGACY_EFFECTS: Record<string, string | null> = {
  explosion: "explosion_medium",
  smoke: "smoke30m",
  bubbles: "prt_bubble",
  sparks: "prt_spark",
  muzzle_flash: "gunflash",
  blood: "prt_blood",
  steam: "vent",
  confetti: null,
  siren_flare: null,
};

function migrateLegacyEffect(a: DirectorActor, where: string, report: SceneNormalizeReport): void {
  const legacy = a as DirectorActor & Record<string, unknown>;
  for (const key of ["effectColor", "effectSecondaryColor", "effectIntensity"]) {
    if (key in legacy) delete legacy[key];
  }
  const ty = (a.effectType ?? "").toLowerCase();
  if (!(ty in LEGACY_EFFECTS)) return;
  const official = LEGACY_EFFECTS[ty];
  if (!official) {
    report.problems.push(`${where}: '${ty}' era um efeito sintético e o jogo não tem equivalente`);
    return;
  }
  if (a.modelName.toLowerCase() === ty) a.modelName = official;
  a.effectType = official;
  report.fixes.push(`${where}: efeito sintético '${ty}' trocado pelo oficial '${official}'`);
}

/** Normalize a whole scene before it reaches the viewport (open project, bridge load/patch). */
export function normalizeDirectorScene(
  proj: Partial<DirectorSceneProject>,
  entries: GameIfpEntry[],
  knownRegions: string[]
): { scene: Partial<DirectorSceneProject>; report: SceneNormalizeReport } {
  const report: SceneNormalizeReport = { fixes: [], problems: [] };
  const scene: Partial<DirectorSceneProject> = { ...proj };
  if (Array.isArray(proj.actors)) {
    scene.actors = proj.actors.map((a) => normalizeDirectorActor(a, entries, report));
  }
  if (Array.isArray(proj.loadedRegions)) {
    scene.loadedRegions = canonicalRegions(proj.loadedRegions, knownRegions, report);
  }
  return { scene, report };
}

/** Map region names to the catalog's exact spelling (region ids are matched case-sensitively). */
export function canonicalRegions(
  names: string[],
  knownRegions: string[],
  report?: SceneNormalizeReport
): string[] {
  if (knownRegions.length === 0) return names;
  return names.map((n) => {
    const hit = knownRegions.find((r) => r.toLowerCase() === n.trim().toLowerCase());
    if (hit && hit !== n) report?.fixes.push(`região '${n}' corrigida para '${hit}'`);
    if (!hit) report?.problems.push(`região '${n}' não existe nesta instalação`);
    return hit ?? n;
  });
}
