import type { EditLink, EditNavi, EditNode, PathGraph } from "../types/paths";

/** Lane width the game uses when placing vehicles on a path (metres). */
export const LANE_WIDTH = 5;
/** Most links one node can hold (4-bit count in the node flags). */
export const MAX_LINKS = 15;

/** Node flag bits (GTA SA `CPathNode`). */
export const NODE_FLAGS = {
  roadblock: 1 << 6,
  boats: 1 << 7,
  emergency: 1 << 8,
  dontWander: 1 << 12,
  highway: 1 << 13,
  parking: 1 << 21,
} as const;

export interface GraphIndex {
  byKey: Map<number, number>;
  naviByKey: Map<number, number>;
}

/** Key → array index maps for nodes and navi nodes. */
export function indexGraph(g: PathGraph): GraphIndex {
  const byKey = new Map<number, number>();
  g.nodes.forEach((n, i) => byKey.set(n.key, i));
  const naviByKey = new Map<number, number>();
  g.navis.forEach((n, i) => naviByKey.set(n.key, i));
  return { byKey, naviByKey };
}

export function keyLabel(key: number): string {
  return key >= 64 << 16 ? `novo #${key - (64 << 16)}` : `${key >>> 16}:${key & 0xffff}`;
}

export function linkLength(a: [number, number, number], b: [number, number, number]): number {
  return Math.min(255, Math.round(Math.hypot(a[0] - b[0], a[1] - b[1], a[2] - b[2])));
}

function unit2(dx: number, dy: number): [number, number] {
  const l = Math.hypot(dx, dy);
  return l < 1e-6 ? [1, 0] : [dx / l, dy / l];
}

export const navi = {
  width: (f: number) => (f & 0xff) / 8,
  /** Lanes running against `dir`. */
  left: (f: number) => (f >> 8) & 7,
  /** Lanes running along `dir` (towards the target node). */
  right: (f: number) => (f >> 11) & 7,
  trafficLight: (f: number) => (f >> 16) & 3,
  with(f: number, patch: { width?: number; left?: number; right?: number; trafficLight?: number }) {
    let out = f;
    if (patch.width !== undefined) out = (out & ~0xff) | (Math.max(0, Math.min(255, Math.round(patch.width * 8))) & 0xff);
    if (patch.left !== undefined) out = (out & ~(7 << 8)) | ((patch.left & 7) << 8);
    if (patch.right !== undefined) out = (out & ~(7 << 11)) | ((patch.right & 7) << 11);
    if (patch.trafficLight !== undefined) out = (out & ~(3 << 16)) | ((patch.trafficLight & 3) << 16);
    return out >>> 0;
  },
};

/** Lanes a vehicle can use going from `from` to `to` over a link whose navi is `nv`. */
export function lanesToward(nv: EditNavi, to: number): { fwd: number; back: number } {
  const along = navi.right(nv.flags);
  const against = navi.left(nv.flags);
  return nv.target === to ? { fwd: along, back: against } : { fwd: against, back: along };
}

/** Move a node, keeping link lengths and the lane nodes of its links consistent. */
export function moveNode(g: PathGraph, idx: GraphIndex, key: number, pos: [number, number, number]): PathGraph {
  const i = idx.byKey.get(key);
  if (i === undefined) return g;
  const node = g.nodes[i]!;
  const delta: [number, number] = [pos[0] - node.pos[0], pos[1] - node.pos[1]];
  const nodes = g.nodes.slice();
  let navis = g.navis;
  const posOf = (k: number) => (k === key ? pos : nodes[idx.byKey.get(k)!]!.pos);
  nodes[i] = {
    ...node,
    pos,
    links: node.links.map((l) => {
      const j = idx.byKey.get(l.to);
      return j === undefined ? l : { ...l, length: linkLength(pos, nodes[j]!.pos) };
    }),
  };
  for (const l of node.links) {
    const j = idx.byKey.get(l.to);
    if (j === undefined) continue;
    const other = nodes[j]!;
    nodes[j] = {
      ...other,
      links: other.links.map((r) => (r.to === key ? { ...r, length: linkLength(pos, other.pos) } : r)),
    };
    if (l.navi !== null) {
      const ni = idx.naviByKey.get(l.navi);
      if (ni === undefined) continue;
      if (navis === g.navis) navis = g.navis.slice();
      const nv = navis[ni]!;
      const target = posOf(nv.target);
      const src = posOf(nv.target === key ? l.to : key);
      navis[ni] = {
        ...nv,
        // The lane node keeps its offset from the link midpoint (some retail ones are off-centre).
        pos: [nv.pos[0] + delta[0] / 2, nv.pos[1] + delta[1] / 2],
        dir: unit2(target[0] - src[0], target[1] - src[1]),
      };
    }
  }
  return { nodes, navis };
}

/** Add an unlinked node; `template` supplies width, flags and network id. */
export function addNode(
  g: PathGraph,
  key: number,
  pos: [number, number, number],
  isVehicle: boolean,
  template: EditNode | null,
): PathGraph {
  const node: EditNode = {
    key,
    is_vehicle: isVehicle,
    pos,
    width: template?.width ?? 0,
    flood_fill: template?.flood_fill ?? 1,
    flags: ((template?.flags ?? 0) & ~0x0f) >>> 0,
    links: [],
  };
  return { nodes: [...g.nodes, node], navis: g.navis };
}

/** Why two nodes cannot be linked, or null when they can. */
export function linkProblem(g: PathGraph, idx: GraphIndex, a: number, b: number): string | null {
  if (a === b) return "Escolha dois nós diferentes.";
  const na = g.nodes[idx.byKey.get(a) ?? -1];
  const nb = g.nodes[idx.byKey.get(b) ?? -1];
  if (!na || !nb) return "Nó não encontrado.";
  if (na.is_vehicle !== nb.is_vehicle) return "Só dá para ligar nós do mesmo tipo (veículo com veículo, pedestre com pedestre).";
  if (na.links.some((l) => l.to === b)) return "Esses nós já estão ligados.";
  if (na.links.length >= MAX_LINKS || nb.links.length >= MAX_LINKS) return `Um nó pode ter no máximo ${MAX_LINKS} ligações.`;
  return null;
}

/** Link two nodes both ways; vehicle links get a new two-way lane node (1 lane each way). */
export function linkNodes(g: PathGraph, idx: GraphIndex, a: number, b: number, newNaviKey: number): PathGraph {
  const ia = idx.byKey.get(a)!;
  const ib = idx.byKey.get(b)!;
  const na = g.nodes[ia]!;
  const nb = g.nodes[ib]!;
  const length = linkLength(na.pos, nb.pos);
  let navis = g.navis;
  let naviKey: number | null = null;
  if (na.is_vehicle) {
    naviKey = newNaviKey;
    const nv: EditNavi = {
      key: newNaviKey,
      pos: [(na.pos[0] + nb.pos[0]) / 2, (na.pos[1] + nb.pos[1]) / 2],
      dir: unit2(na.pos[0] - nb.pos[0], na.pos[1] - nb.pos[1]),
      flags: navi.with(0, { width: Math.max(na.width, nb.width), left: 1, right: 1 }),
      target: a,
    };
    navis = [...g.navis, nv];
  }
  const mk = (to: number): EditLink => ({ to, navi: naviKey, length, intersection_flags: 0 });
  const nodes = g.nodes.slice();
  nodes[ia] = { ...na, links: [...na.links, mk(b)] };
  nodes[ib] = { ...nb, links: [...nb.links, mk(a)] };
  return { nodes, navis };
}

/** Remove the link between two nodes (both directions) and its lane node. */
export function unlinkNodes(g: PathGraph, idx: GraphIndex, a: number, b: number): PathGraph {
  const ia = idx.byKey.get(a);
  const ib = idx.byKey.get(b);
  if (ia === undefined || ib === undefined) return g;
  const nodes = g.nodes.slice();
  const na = nodes[ia]!;
  const nb = nodes[ib]!;
  const naviKeys = new Set<number>();
  for (const l of [...na.links.filter((l) => l.to === b), ...nb.links.filter((l) => l.to === a)]) {
    if (l.navi !== null) naviKeys.add(l.navi);
  }
  nodes[ia] = { ...na, links: na.links.filter((l) => l.to !== b) };
  nodes[ib] = { ...nb, links: nb.links.filter((l) => l.to !== a) };
  // Drop lane nodes nothing references any more.
  const stillUsed = new Set<number>();
  for (const n of [nodes[ia]!, nodes[ib]!]) for (const l of n.links) if (l.navi !== null) stillUsed.add(l.navi);
  const drop = [...naviKeys].filter((k) => !stillUsed.has(k));
  const navis = drop.length ? g.navis.filter((nv) => !drop.includes(nv.key)) : g.navis;
  return { nodes, navis };
}

/** Delete a node with all its links. */
export function deleteNode(g: PathGraph, idx: GraphIndex, key: number): PathGraph {
  const i = idx.byKey.get(key);
  if (i === undefined) return g;
  let out = g;
  for (const l of g.nodes[i]!.links) {
    out = unlinkNodes(out, indexGraph(out), key, l.to);
  }
  return { nodes: out.nodes.filter((n) => n.key !== key), navis: out.navis };
}

export function updateNode(g: PathGraph, idx: GraphIndex, key: number, patch: Partial<Omit<EditNode, "key" | "links">>): PathGraph {
  const i = idx.byKey.get(key);
  if (i === undefined) return g;
  const nodes = g.nodes.slice();
  nodes[i] = { ...nodes[i]!, ...patch };
  return { nodes, navis: g.navis };
}

export function updateNavi(g: PathGraph, idx: GraphIndex, key: number, flags: number): PathGraph {
  const i = idx.naviByKey.get(key);
  if (i === undefined) return g;
  const navis = g.navis.slice();
  navis[i] = { ...navis[i]!, flags };
  return { nodes: g.nodes, navis };
}

/** Whether a vehicle may drive from `from` along `link` (one-way links have 0 lanes one way). */
function canTraverse(g: PathGraph, idx: GraphIndex, link: EditLink): boolean {
  if (link.navi === null) return true;
  const nv = g.navis[idx.naviByKey.get(link.navi) ?? -1];
  if (!nv) return true;
  const { fwd, back } = lanesToward(nv, link.to);
  return fwd > 0 || (fwd === 0 && back === 0);
}

/** Shortest route (A*) between two nodes of the same kind, as node keys; null if unreachable. */
export function findRoute(g: PathGraph, idx: GraphIndex, start: number, goal: number): number[] | null {
  const si = idx.byKey.get(start);
  const gi = idx.byKey.get(goal);
  if (si === undefined || gi === undefined) return null;
  const goalPos = g.nodes[gi]!.pos;
  const h = (i: number) => {
    const p = g.nodes[i]!.pos;
    return Math.hypot(p[0] - goalPos[0], p[1] - goalPos[1], p[2] - goalPos[2]);
  };
  const dist = new Map<number, number>([[si, 0]]);
  const prev = new Map<number, number>();
  // Binary heap of [f, nodeIndex].
  const heap: Array<[number, number]> = [[h(si), si]];
  const push = (item: [number, number]) => {
    heap.push(item);
    let c = heap.length - 1;
    while (c > 0) {
      const p = (c - 1) >> 1;
      if (heap[p]![0] <= heap[c]![0]) break;
      [heap[p], heap[c]] = [heap[c]!, heap[p]!];
      c = p;
    }
  };
  const pop = (): [number, number] | undefined => {
    const top = heap[0];
    const last = heap.pop();
    if (heap.length > 0 && last) {
      heap[0] = last;
      let c = 0;
      for (;;) {
        const l = 2 * c + 1;
        const r = l + 1;
        let m = c;
        if (l < heap.length && heap[l]![0] < heap[m]![0]) m = l;
        if (r < heap.length && heap[r]![0] < heap[m]![0]) m = r;
        if (m === c) break;
        [heap[m], heap[c]] = [heap[c]!, heap[m]!];
        c = m;
      }
    }
    return top;
  };
  const closed = new Set<number>();
  for (let item = pop(); item; item = pop()) {
    const u = item[1];
    if (u === gi) break;
    if (closed.has(u)) continue;
    closed.add(u);
    const nu = g.nodes[u]!;
    for (const l of nu.links) {
      const v = idx.byKey.get(l.to);
      if (v === undefined || closed.has(v) || !canTraverse(g, idx, l)) continue;
      const pv = g.nodes[v]!.pos;
      const nd = dist.get(u)! + Math.hypot(pv[0] - nu.pos[0], pv[1] - nu.pos[1], pv[2] - nu.pos[2]);
      if (nd < (dist.get(v) ?? Infinity)) {
        dist.set(v, nd);
        prev.set(v, u);
        push([nd + h(v), v]);
      }
    }
  }
  if (!dist.has(gi)) return null;
  const out: number[] = [];
  for (let c: number | undefined = gi; c !== undefined; c = prev.get(c)) out.push(g.nodes[c]!.key);
  return out.reverse();
}

/** Random next node for wandering: never straight back unless it is a dead end. */
export function wanderNext(g: PathGraph, idx: GraphIndex, prev: number | null, cur: number): number | null {
  const n = g.nodes[idx.byKey.get(cur) ?? -1];
  if (!n) return null;
  const options = n.links.filter((l) => idx.byKey.has(l.to) && canTraverse(g, idx, l));
  const forward = options.filter((l) => l.to !== prev);
  const pick = forward.length ? forward : options;
  if (pick.length === 0) return null;
  return pick[Math.floor(Math.random() * pick.length)]!.to;
}

/**
 * World points to follow from node `a` to node `b`: vehicles keep to the right-hand lane the
 * way the game places them (half the median plus half a lane from the centre line on two-way
 * roads, the rightmost lane on one-way roads); pedestrians walk the centre line.
 */
export function segmentPoints(g: PathGraph, idx: GraphIndex, a: number, b: number): [number, number, number][] {
  const na = g.nodes[idx.byKey.get(a) ?? -1];
  const nb = g.nodes[idx.byKey.get(b) ?? -1];
  if (!na || !nb) return [];
  let offset = 0;
  const link = na.links.find((l) => l.to === b);
  if (na.is_vehicle && link?.navi != null) {
    const nv = g.navis[idx.naviByKey.get(link.navi) ?? -1];
    if (nv) {
      const { fwd, back } = lanesToward(nv, b);
      if (fwd > 0) {
        offset = back === 0 ? (0.5 * fwd - 0.5) * LANE_WIDTH : navi.width(nv.flags) * 0.5 + 0.5 * LANE_WIDTH;
      }
    }
  }
  const [dx, dy] = unit2(nb.pos[0] - na.pos[0], nb.pos[1] - na.pos[1]);
  // Right of travel in GTA's Z-up frame (X east, Y north).
  const rx = dy * offset;
  const ry = -dx * offset;
  return [
    [na.pos[0] + rx, na.pos[1] + ry, na.pos[2]],
    [nb.pos[0] + rx, nb.pos[1] + ry, nb.pos[2]],
  ];
}
