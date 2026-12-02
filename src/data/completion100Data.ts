import type { SaveGameData } from "../api/savegameApi";

export interface CollectiblePoint {
  id: number;
  x: number;
  y: number;
  type?: string;
  color?: string;
  block20Index?: number;
}

export interface CompletionTaskItem {
  id: string;
  title: string;
  /** Lowercase texture name inside models/hud.txd (e.g. "radar_sweet", "radar_school") */
  icon: string;
  /** Optional giver / location label shown subtly */
  giver?: string;
  /** Evaluates true if detected as completed in the loaded .b savegame; null if cannot be auto-detected reliably */
  check: (data: SaveGameData) => boolean | null;
}

export interface CompletionCategory {
  id: string;
  title: string;
  icon: string;
  items: CompletionTaskItem[];
}

export const HORSESHOES: CollectiblePoint[] = [
  { id: 1, x: 1224.0, y: 2617.0 }, { id: 2, x: 2323.0, y: 1284.0 }, { id: 3, x: 2035.0, y: 2305.0 }, { id: 4, x: 2491.0, y: 2263.0 }, { id: 5, x: 1433.0, y: 2796.0 },
  { id: 6, x: 2071.0, y: 712.0 }, { id: 7, x: 2239.0, y: 1839.0 }, { id: 8, x: 2583.0, y: 2387.0 }, { id: 9, x: 2864.0, y: 857.0 }, { id: 10, x: 2612.0, y: 2200.0 },
  { id: 11, x: 2274.0, y: 1507.0 }, { id: 12, x: 2184.0, y: 2529.0 }, { id: 13, x: 1863.0, y: 2314.0 }, { id: 14, x: 2054.0, y: 2434.0 }, { id: 15, x: 1603.0, y: 1435.0 },
  { id: 16, x: 1362.92, y: 1015.24 }, { id: 17, x: 2058.7, y: 2159.1 }, { id: 18, x: 2003.0, y: 1672.0 }, { id: 19, x: 2238.0, y: 1135.0 }, { id: 20, x: 1934.06, y: 988.79 },
  { id: 21, x: 1768.0, y: 2847.0 }, { id: 22, x: 1084.0, y: 1076.0 }, { id: 23, x: 2879.0, y: 2522.0 }, { id: 24, x: 2371.0, y: 2009.0 }, { id: 25, x: 1521.0, y: 1690.0 },
  { id: 26, x: 2417.0, y: 1281.0 }, { id: 27, x: 1376.0, y: 2304.0 }, { id: 28, x: 1393.0, y: 1832.0 }, { id: 29, x: 984.0, y: 2563.0 }, { id: 30, x: 1767.0, y: 601.0 },
  { id: 31, x: 2108.0, y: 1003.0 }, { id: 32, x: 2705.98, y: 1862.52 }, { id: 33, x: 2493.0, y: 922.0 }, { id: 34, x: 1881.0, y: 2846.0 }, { id: 35, x: 2020.0, y: 2352.0 },
  { id: 36, x: 1680.3, y: 2226.86 }, { id: 37, x: 1462.0, y: 936.0 }, { id: 38, x: 2125.5, y: 789.23 }, { id: 39, x: 2588.0, y: 1902.0 }, { id: 40, x: 919.0, y: 2070.0 },
  { id: 41, x: 2173.0, y: 2465.0 }, { id: 42, x: 2031.25, y: 2207.33 }, { id: 43, x: 2509.0, y: 1144.0 }, { id: 44, x: 2215.0, y: 1968.0 }, { id: 45, x: 2626.0, y: 2841.0 },
  { id: 46, x: 2440.08, y: 2161.07 }, { id: 47, x: 1582.0, y: 2401.0 }, { id: 48, x: 2077.0, y: 1912.0 }, { id: 49, x: 970.0, y: 1787.0 }, { id: 50, x: 1526.22, y: 751.0 }
];

export const PHOTOS: CollectiblePoint[] = [
  { id: 1, x: -2511.28, y: -672.99 }, { id: 2, x: -2723.63, y: -314.72 }, { id: 3, x: -1737.71, y: -579.55 }, { id: 4, x: -1486.08, y: 920.04 }, { id: 5, x: -1269.82, y: 963.63 },
  { id: 6, x: -1650.01, y: 422.0 }, { id: 7, x: -1851.72, y: -96.73 }, { id: 8, x: -2732.0, y: -244.0 }, { id: 9, x: -2802.75, y: 375.47 }, { id: 10, x: -2773.04, y: 783.45 },
  { id: 11, x: -2680.07, y: 1590.8 }, { id: 12, x: -2476.75, y: 1543.44 }, { id: 13, x: -1879.04, y: 1456.52 }, { id: 14, x: -1561.55, y: 655.19 }, { id: 15, x: -1325.15, y: 494.19 },
  { id: 16, x: -1941.41, y: 137.72 }, { id: 17, x: -2153.23, y: 462.25 }, { id: 18, x: -2243.96, y: 577.76 }, { id: 19, x: -2051.0, y: 456.0 }, { id: 20, x: -1951.0, y: 659.0 },
  { id: 21, x: -2064.0, y: 926.0 }, { id: 22, x: -2357.33, y: 1017.01 }, { id: 23, x: -2072.0, y: 1066.0 }, { id: 24, x: -1744.0, y: 972.46 }, { id: 25, x: -1941.0, y: 883.0 },
  { id: 26, x: -1839.51, y: 1086.88 }, { id: 27, x: -1704.8, y: 1338.0 }, { id: 28, x: -2346.62, y: 536.85 }, { id: 29, x: -2443.0, y: 755.0 }, { id: 30, x: -2765.0, y: 375.0 },
  { id: 31, x: -2880.31, y: -935.83 }, { id: 32, x: -2083.0, y: -808.0 }, { id: 33, x: -1954.0, y: -760.0 }, { id: 34, x: -964.53, y: -331.59 }, { id: 35, x: -1689.0, y: 51.0 },
  { id: 36, x: -2080.0, y: 256.05 }, { id: 37, x: -2413.0, y: 331.0 }, { id: 38, x: -2244.42, y: 731.32 }, { id: 39, x: -2462.0, y: 369.0 }, { id: 40, x: -1124.44, y: -153.15 },
  { id: 41, x: -1275.78, y: 53.68 }, { id: 42, x: -2430.0, y: 38.0 }, { id: 43, x: -2591.0, y: 162.0 }, { id: 44, x: -2591.0, y: -16.0 }, { id: 45, x: -2648.0, y: -5.0 },
  { id: 46, x: -2593.0, y: 56.0 }, { id: 47, x: -1619.31, y: 1341.39 }, { id: 48, x: -2307.0, y: 207.0 }, { id: 49, x: -2343.0, y: -79.0 }, { id: 50, x: -1906.66, y: 518.58 }
];

export const OYSTERS: CollectiblePoint[] = [
  { id: 1, x: 979.0, y: -2210.0 }, { id: 2, x: 2750.0, y: -2584.0 }, { id: 3, x: 1279.0, y: -806.0 }, { id: 4, x: 2945.13, y: -2051.93 }, { id: 5, x: 67.0, y: -1018.0 },
  { id: 6, x: 2327.0, y: -2662.0 }, { id: 7, x: 2621.0, y: -2506.0 }, { id: 8, x: 1249.0, y: -2687.0 }, { id: 9, x: 725.0, y: -1849.0 }, { id: 10, x: 723.0, y: -1586.0 },
  { id: 11, x: 155.0, y: -1975.0 }, { id: 12, x: 1968.0, y: -1203.0 }, { id: 13, x: -2657.0, y: 1564.0 }, { id: 14, x: -1252.0, y: 501.0 }, { id: 15, x: -1625.0, y: 4.0 },
  { id: 16, x: -1484.0, y: 1489.0 }, { id: 17, x: -2505.406, y: 1543.724 }, { id: 18, x: -2727.0, y: -469.0 }, { id: 19, x: -1266.0, y: 966.0 }, { id: 20, x: -1013.0, y: 478.0 },
  { id: 21, x: -1364.0, y: 390.0 }, { id: 22, x: 2578.0, y: 2382.0 }, { id: 23, x: 2090.0, y: 1898.0 }, { id: 24, x: 2130.0, y: 1152.0 }, { id: 25, x: 2013.0, y: 1670.0 },
  { id: 26, x: 2531.0, y: 1569.0 }, { id: 27, x: 2998.0, y: 2998.0 }, { id: 28, x: -832.0, y: 925.0 }, { id: 29, x: 486.0, y: -253.0 }, { id: 30, x: -90.0, y: -910.0 },
  { id: 31, x: 26.43, y: -1320.94 }, { id: 32, x: -207.0, y: -1682.0 }, { id: 33, x: -1672.0, y: -1641.0 }, { id: 34, x: -1175.0, y: -2639.0 }, { id: 35, x: -1097.0, y: -2858.0 },
  { id: 36, x: -2889.0, y: -1042.0 }, { id: 37, x: -659.0, y: 874.0 }, { id: 38, x: -955.0, y: 2628.0 }, { id: 39, x: -1066.0, y: 2197.0 }, { id: 40, x: 40.0, y: -531.0 },
  { id: 41, x: -765.0, y: 247.0 }, { id: 42, x: 2098.0, y: -108.0 }, { id: 43, x: 2767.0, y: 470.0 }, { id: 44, x: -783.0, y: 2116.0 }, { id: 45, x: -821.0, y: 1374.0 },
  { id: 46, x: -2110.5, y: 2329.72 }, { id: 47, x: -1538.0, y: 1708.0 }, { id: 48, x: -2685.0, y: 2153.0 }, { id: 49, x: 796.0, y: 2939.0 }, { id: 50, x: 2179.0, y: 235.0 }
];

export const TAGS: CollectiblePoint[] = [
  { id: 1, type: "tag_temple", color: "#8d49b3", x: 944.27, y: -985.82, block20Index: 86 },
  { id: 2, type: "tag_temple", color: "#8d49b3", x: 1072.91, y: -1012.8, block20Index: 87 },
  { id: 3, type: "tag_temple", color: "#8d49b3", x: 1206.25, y: -1162, block20Index: 88 },
  { id: 4, type: "tag_temple", color: "#8d49b3", x: 1098.81, y: -1292.55, block20Index: 89 },
  { id: 5, type: "tag_front", color: "#522b67", x: 482.63, y: -1761.59, block20Index: 90 },
  { id: 6, type: "tag_temple", color: "#8d49b3", x: 399.01, y: -2066.88, block20Index: 91 },
  { id: 7, type: "tag_temple", color: "#8d49b3", x: 466.98, y: -1283.02, block20Index: 92 },
  { id: 8, type: "tag_temple", color: "#8d49b3", x: 583.46, y: -1502.11, block20Index: 93 },
  { id: 9, type: "tag_front", color: "#522b67", x: 1295.18, y: -1465.22, block20Index: 81 },
  { id: 10, type: "tag_kilo", color: "#4b3064", x: 1271.48, y: -1662.32, block20Index: 82 },
  { id: 11, type: "tag_temple", color: "#8d49b3", x: 810.57, y: -1797.57, block20Index: 83 },
  { id: 12, type: "tag_temple", color: "#8d49b3", x: 730.45, y: -1482.01, block20Index: 84 },
  { id: 13, type: "tag_temple", color: "#8d49b3", x: 947.48, y: -1466.72, block20Index: 85 },
  { id: 14, type: "tag_kilo", color: "#4b3064", x: 2065.44, y: -1897.23, block20Index: 21 },
  { id: 15, type: "tag_seville", color: "#447b4b", x: 2763, y: -2012.11, block20Index: 22 },
  { id: 16, type: "tag_temple", color: "#8d49b3", x: 2379.32, y: -2166.22, block20Index: 23 },
  { id: 17, type: "tag_kilo", color: "#4b3064", x: 2134.33, y: -2011.2, block20Index: 24 },
  { id: 18, type: "tag_rollin", color: "#723a93", x: 2392.36, y: -1914.57, block20Index: 25 },
  { id: 19, type: "tag_rollin", color: "#723a93", x: 2430.33, y: -1997.91, block20Index: 26 },
  { id: 20, type: "tag_rollin", color: "#723a93", x: 2587.32, y: -2063.52, block20Index: 27 },
  { id: 21, type: "tag_front", color: "#522b67", x: 2704.2, y: -1966.69, block20Index: 28 },
  { id: 22, type: "tag_front", color: "#522b67", x: 2489.24, y: -1959.07, block20Index: 29 },
  { id: 23, type: "tag_azteca", color: "#00b1ea", x: 2273.9, y: -2265.8, block20Index: 30 },
  { id: 24, type: "tag_azteca", color: "#00b1ea", x: 2173.59, y: -2165.19, block20Index: 31 },
  { id: 25, type: "tag_vagos", color: "#efc316", x: 2273.2, y: -2529.12, block20Index: 32 },
  { id: 26, type: "tag_vagos", color: "#efc316", x: 2704.23, y: -2144.3, block20Index: 33 },
  { id: 27, type: "tag_seville", color: "#447b4b", x: 2794.53, y: -1906.81, block20Index: 34 },
  { id: 28, type: "tag_seville", color: "#447b4b", x: 2812.94, y: -1942.07, block20Index: 35 },
  { id: 29, type: "tag_seville", color: "#447b4b", x: 2874.5, y: -1909.38, block20Index: 36 },
  { id: 30, type: "tag_kilo", color: "#4b3064", x: 1783.97, y: -2156.54, block20Index: 11 },
  { id: 31, type: "tag_rollin", color: "#723a93", x: 1574.71, y: -2691.88, block20Index: 12 },
  { id: 32, type: "tag_vagos", color: "#efc316", x: 1118.91, y: -2008.24, block20Index: 13 },
  { id: 33, type: "tag_azteca", color: "#00b1ea", x: 1850.01, y: -1876.84, block20Index: 14 },
  { id: 34, type: "tag_azteca", color: "#00b1ea", x: 1889.24, y: -1982.51, block20Index: 15 },
  { id: 35, type: "tag_azteca", color: "#00b1ea", x: 1950.62, y: -2034.4, block20Index: 16 },
  { id: 36, type: "tag_azteca", color: "#00b1ea", x: 1936.88, y: -2134.91, block20Index: 17 },
  { id: 37, type: "tag_azteca", color: "#00b1ea", x: 1808.34, y: -2092.27, block20Index: 18 },
  { id: 38, type: "tag_kilo", color: "#4b3064", x: 1624.63, y: -2296.24, block20Index: 19 },
  { id: 39, type: "tag_rollin", color: "#723a93", x: 1071.14, y: -1863.79, block20Index: 20 },
  { id: 40, type: "tag_kilo", color: "#4b3064", x: 1498.63, y: -1207.35, block20Index: 6 },
  { id: 41, type: "tag_vagos", color: "#efc316", x: 1732.73, y: -963.08, block20Index: 7 },
  { id: 42, type: "tag_azteca", color: "#00b1ea", x: 1746.75, y: -1359.77, block20Index: 8 },
  { id: 43, type: "tag_kilo", color: "#4b3064", x: 1519.42, y: -1010.95, block20Index: 9 },
  { id: 44, type: "tag_kilo", color: "#4b3064", x: 1687.23, y: -1239.13, block20Index: 10 },
  { id: 45, type: "tag_kilo", color: "#4b3064", x: 1549.89, y: -1714.52, block20Index: 0 },
  { id: 46, type: "tag_rollin", color: "#723a93", x: 1448.23, y: -1755.9, block20Index: 1 },
  { id: 47, type: "tag_vagos", color: "#efc316", x: 1332.13, y: -1722.3, block20Index: 2 },
  { id: 48, type: "tag_azteca", color: "#00b1ea", x: 1724.73, y: -1741.5, block20Index: 3 },
  { id: 49, type: "tag_azteca", color: "#00b1ea", x: 1767.21, y: -1617.54, block20Index: 4 },
  { id: 50, type: "tag_azteca", color: "#00b1ea", x: 1799.13, y: -1708.77, block20Index: 5 },
  { id: 51, type: "tag_01", color: "#b584f8", x: 2046.41, y: -1635.84, block20Index: 94 },
  { id: 52, type: "tag_01", color: "#b584f8", x: 2066.43, y: -1652.48, block20Index: 95 },
  { id: 53, type: "tag_01", color: "#b584f8", x: 2102.2, y: -1648.76, block20Index: 96 },
  { id: 54, type: "tag_01", color: "#b584f8", x: 2399.41, y: -1552.03, block20Index: 97 },
  { id: 55, type: "tag_01", color: "#b584f8", x: 2353.54, y: -1508.21, block20Index: 98 },
  { id: 56, type: "tag_01", color: "#b584f8", x: 2394.1, y: -1468.37, block20Index: 99 },
  { id: 57, type: "tag_vagos", color: "#efc316", x: 2841.37, y: -1312.96, block20Index: 59 },
  { id: 58, type: "tag_vagos", color: "#efc316", x: 2820.34, y: -1190.98, block20Index: 60 },
  { id: 59, type: "tag_vagos", color: "#efc316", x: 2766.09, y: -1197.14, block20Index: 61 },
  { id: 60, type: "tag_vagos", color: "#efc316", x: 2756.01, y: -1388.13, block20Index: 62 },
  { id: 61, type: "tag_vagos", color: "#efc316", x: 2821.23, y: -1465.09, block20Index: 63 },
  { id: 62, type: "tag_vagos", color: "#efc316", x: 2767.78, y: -1621.19, block20Index: 64 },
  { id: 63, type: "tag_vagos", color: "#efc316", x: 2767.76, y: -1819.95, block20Index: 65 },
  { id: 64, type: "tag_vagos", color: "#efc316", x: 2667.89, y: -1469.13, block20Index: 66 },
  { id: 65, type: "tag_vagos", color: "#efc316", x: 2612.93, y: -1390.77, block20Index: 67 },
  { id: 66, type: "tag_vagos", color: "#efc316", x: 2536.22, y: -1352.77, block20Index: 68 },
  { id: 67, type: "tag_vagos", color: "#efc316", x: 2580.95, y: -1274.09, block20Index: 69 },
  { id: 68, type: "tag_vagos", color: "#efc316", x: 2603.16, y: -1197.81, block20Index: 70 },
  { id: 69, type: "tag_front", color: "#522b67", x: 2542.95, y: -1363.24, block20Index: 71 },
  { id: 70, type: "tag_kilo", color: "#4b3064", x: 2462.27, y: -1541.41, block20Index: 72 },
  { id: 71, type: "tag_rollin", color: "#723a93", x: 2522.46, y: -1478.74, block20Index: 73 },
  { id: 72, type: "tag_kilo", color: "#4b3064", x: 2346.52, y: -1350.78, block20Index: 74 },
  { id: 73, type: "tag_rollin", color: "#723a93", x: 2322.45, y: -1254.41, block20Index: 75 },
  { id: 74, type: "tag_kilo", color: "#4b3064", x: 2273.02, y: -1687.43, block20Index: 76 },
  { id: 75, type: "tag_kilo", color: "#4b3064", x: 2422.91, y: -1682.3, block20Index: 77 },
  { id: 76, type: "tag_vagos", color: "#efc316", x: 2576.82, y: -1143.27, block20Index: 78 },
  { id: 77, type: "tag_vagos", color: "#efc316", x: 2621.51, y: -1092.2, block20Index: 79 },
  { id: 78, type: "tag_vagos", color: "#efc316", x: 2797.92, y: -1097.7, block20Index: 80 },
  { id: 79, type: "tag_front", color: "#522b67", x: 2162.78, y: -1786.07, block20Index: 37 },
  { id: 80, type: "tag_front", color: "#522b67", x: 2034.4, y: -1801.67, block20Index: 38 },
  { id: 81, type: "tag_front", color: "#522b67", x: 1910.16, y: -1779.66, block20Index: 39 },
  { id: 82, type: "tag_front", color: "#522b67", x: 1837.2, y: -1814.19, block20Index: 40 },
  { id: 83, type: "tag_front", color: "#522b67", x: 1837.66, y: -1640.38, block20Index: 41 },
  { id: 84, type: "tag_front", color: "#522b67", x: 1959.4, y: -1577.76, block20Index: 42 },
  { id: 85, type: "tag_front", color: "#522b67", x: 2074.18, y: -1579.15, block20Index: 43 },
  { id: 86, type: "tag_rollin", color: "#723a93", x: 2182.23, y: -1467.9, block20Index: 44 },
  { id: 87, type: "tag_rollin", color: "#723a93", x: 2132.23, y: -1258.09, block20Index: 45 },
  { id: 88, type: "tag_rollin", color: "#723a93", x: 2233.95, y: -1367.62, block20Index: 46 },
  { id: 89, type: "tag_rollin", color: "#723a93", x: 2224.77, y: -1193.06, block20Index: 47 },
  { id: 90, type: "tag_rollin", color: "#723a93", x: 2119.2, y: -1196.62, block20Index: 48 },
  { id: 91, type: "tag_kilo", color: "#4b3064", x: 1974.09, y: -1351.16, block20Index: 49 },
  { id: 92, type: "tag_kilo", color: "#4b3064", x: 2093.76, y: -1413.45, block20Index: 50 },
  { id: 93, type: "tag_kilo", color: "#4b3064", x: 1969.59, y: -1289.7, block20Index: 51 },
  { id: 94, type: "tag_kilo", color: "#4b3064", x: 1966.95, y: -1174.73, block20Index: 52 },
  { id: 95, type: "tag_kilo", color: "#4b3064", x: 1911.87, y: -1064.4, block20Index: 53 },
  { id: 96, type: "tag_vagos", color: "#efc316", x: 2281.46, y: -1118.96, block20Index: 54 },
  { id: 97, type: "tag_vagos", color: "#efc316", x: 2239.78, y: -999.75, block20Index: 55 },
  { id: 98, type: "tag_vagos", color: "#efc316", x: 2122.69, y: -1060.9, block20Index: 56 },
  { id: 99, type: "tag_vagos", color: "#efc316", x: 2062.72, y: -996.46, block20Index: 57 },
  { id: 100, type: "tag_vagos", color: "#efc316", x: 2076.73, y: -1071.13, block20Index: 58 },
];

// Helpers to read Block 1 / Block 6 / Block 16 / Block 20 safely
const g = (d: SaveGameData, k: string): number => d.completion?.script_globals?.[k] ?? 0;
const st = (d: SaveGameData, k: string): number => d.completion?.stats_extra?.[k] ?? 0;

function hasPropertyNear(d: SaveGameData, x: number, y: number, radius = 90): boolean {
  const list = d.completion?.collectibles ?? [];
  for (const p of list) {
    if (p.kind !== "property") continue;
    const dist = Math.hypot(p.x - x, p.y - y);
    if (dist <= radius) return p.collected;
  }
  return false;
}

function countCollected(d: SaveGameData, kind: "horseshoe" | "oyster" | "snapshot"): number {
  const list = d.completion?.collectibles ?? [];
  return list.filter((p) => p.kind === kind && p.collected).length;
}

const story = (
  id: string,
  title: string,
  icon: string,
  giver: string,
  check: (d: SaveGameData) => boolean | null
): CompletionTaskItem => ({ id, title, icon, giver, check });

export const COMPLETION_CATEGORIES: CompletionCategory[] = [
  {
    id: "story",
    title: "Missões da História (86)",
    icon: "radar_cj",
    items: [
      // Intro (var[448])
      story("s01", "In the Beginning, Big Smoke & Sweet & Kendl", "radar_bigsmoke", "Introdução", (d) => g(d, "intro") >= 1),
      story("s02", "Ryder", "radar_ryder", "Ryder", (d) => g(d, "intro") >= 2),
      // Sweet LS (var[452])
      story("s03", "Tagging Up Turf", "radar_sweet", "Sweet", (d) => g(d, "sweet") >= 1),
      story("s04", "Cleaning the Hood", "radar_sweet", "Sweet", (d) => g(d, "sweet") >= 2),
      story("s05", "Drive-Thru", "radar_sweet", "Sweet", (d) => g(d, "sweet") >= 3),
      story("s06", "Nines and AKs", "radar_sweet", "Sweet", (d) => g(d, "sweet") >= 4),
      story("s07", "Drive-By", "radar_sweet", "Sweet", (d) => g(d, "sweet") >= 5),
      story("s08", "Sweet's Girl", "radar_sweet", "Sweet", (d) => g(d, "sweet") >= 6),
      story("s09", "Cesar Vialpando", "radar_sweet", "Sweet", (d) => g(d, "sweet") >= 7 || g(d, "cesar_vialpando") >= 1),
      // Ryder (var[453])
      story("s10", "Home Invasion", "radar_ryder", "Ryder", (d) => g(d, "ryder") >= 1),
      story("s11", "Catalyst", "radar_ryder", "Ryder", (d) => g(d, "ryder") >= 2),
      story("s12", "Robbing Uncle Sam", "radar_ryder", "Ryder", (d) => g(d, "ryder") >= 3),
      // Big Smoke (var[454])
      story("s13", "OG Loc", "radar_bigsmoke", "Big Smoke", (d) => g(d, "smoke") >= 1),
      story("s14", "Running Dog", "radar_bigsmoke", "Big Smoke", (d) => g(d, "smoke") >= 2),
      story("s15", "Wrong Side of the Tracks", "radar_bigsmoke", "Big Smoke", (d) => g(d, "smoke") >= 3),
      story("s16", "Just Business", "radar_bigsmoke", "Big Smoke", (d) => g(d, "smoke") >= 4),
      // OG Loc (var[455])
      story("s17", "Life's a Beach", "radar_ogloc", "OG Loc", (d) => g(d, "ogloc") >= 1),
      story("s18", "Madd Dogg's Rhymes", "radar_ogloc", "OG Loc", (d) => g(d, "ogloc") >= 2),
      story("s19", "Management Issues", "radar_ogloc", "OG Loc", (d) => g(d, "ogloc") >= 3),
      story("s20", "House Party", "radar_ogloc", "OG Loc", (d) => g(d, "ogloc") >= 4),
      // C.R.A.S.H. LS (var[456]) & Sweet Finale (var[452], var[458])
      story("s21", "Burning Desire", "radar_crash1", "C.R.A.S.H.", (d) => g(d, "crash_ls") >= 1),
      story("s22", "Gray Imports", "radar_crash1", "C.R.A.S.H.", (d) => g(d, "crash_ls") >= 2),
      story("s23", "Doberman", "radar_sweet", "Sweet", (d) => g(d, "sweet") >= 8),
      story("s24", "Los Sepulcros", "radar_sweet", "Sweet", (d) => g(d, "sweet") >= 9),
      story("s25", "Reuniting the Families", "radar_sweet", "Sweet", (d) => g(d, "la1fin") >= 1),
      story("s26", "The Green Sabre", "radar_sweet", "Sweet", (d) => g(d, "la1fin") >= 2),
      // Badlands (var[493], var[492], var[491])
      story("s27", "Badlands", "radar_crash1", "C.R.A.S.H.", (d) => g(d, "bcrash") >= 1),
      story("s28", "First Date & Tanker Commander", "radar_catalinapink", "Catalina", (d) => g(d, "catalina") >= 1),
      story("s29", "Body Harvest", "radar_thetruth", "The Truth", (d) => g(d, "truth") >= 1),
      story("s30", "First Base & Local Liquor Store", "radar_catalinapink", "Catalina", (d) => g(d, "catalina") >= 2),
      story("s31", "Gone Courting & Against All Odds", "radar_catalinapink", "Catalina", (d) => g(d, "catalina") >= 3),
      story("s32", "Made in Heaven & Small Town Bank", "radar_catalinapink", "Catalina", (d) => g(d, "catalina") >= 4),
      story("s33", "Are You Going to San Fierro?", "radar_thetruth", "The Truth", (d) => g(d, "truth") >= 2),
      // San Fierro Garage & Syndicate & Woozie
      story("s34", "Wear Flowers in Your Hair", "radar_cj", "Doherty Garage", (d) => g(d, "garage") >= 1),
      story("s35", "555 We-Tip", "radar_crash1", "C.R.A.S.H.", (d) => g(d, "scra") >= 1),
      story("s36", "Deconstruction", "radar_cj", "Doherty Garage", (d) => g(d, "garage") >= 2),
      story("s37", "Photo Opportunity", "radar_cesarviapando", "Cesar", (d) => g(d, "synd") >= 1),
      story("s38", "Jizzy", "radar_locosyndicate", "Loco Syndicate", (d) => g(d, "synd") >= 2),
      story("s39", "T-Bone Mendez", "radar_locosyndicate", "Loco Syndicate", (d) => g(d, "synd") >= 3),
      story("s40", "Mike Toreno", "radar_locosyndicate", "Loco Syndicate", (d) => g(d, "synd") >= 4),
      story("s41", "Outrider", "radar_locosyndicate", "Loco Syndicate", (d) => g(d, "synd") >= 5),
      story("s42", "Snail Trail", "radar_crash1", "C.R.A.S.H.", (d) => g(d, "scra") >= 2),
      story("s43", "Ice Cold Killa", "radar_cj", "Doherty Garage", (d) => g(d, "synd") >= 6),
      story("s44", "Pier 69", "radar_woozie", "Woozie", (d) => g(d, "synd") >= 7),
      story("s45", "Toreno's Last Flight", "radar_woozie", "Woozie", (d) => g(d, "synd") >= 8),
      story("s46", "Mountain Cloud Boys", "radar_woozie", "Woozie", (d) => g(d, "wuzi") >= 1),
      story("s47", "Ran Fa Li", "radar_woozie", "Woozie", (d) => g(d, "wuzi") >= 2),
      story("s48", "Lure", "radar_woozie", "Woozie", (d) => g(d, "wuzi") >= 3),
      story("s49", "Amphibious Assault", "radar_woozie", "Woozie", (d) => g(d, "wuzi") >= 4),
      story("s50", "The Da Nang Thang", "radar_woozie", "Woozie", (d) => g(d, "wuzi") >= 5),
      story("s51", "Yay Ka-Boom-Boom", "radar_cj", "Doherty Garage", (d) => g(d, "synd") >= 9),
      // Desert / Toreno (var[593])
      story("s52", "Monster", "radar_toreno", "Mike Toreno", (d) => g(d, "desert") >= 1),
      story("s53", "Highjack", "radar_toreno", "Mike Toreno", (d) => g(d, "desert") >= 2),
      story("s54", "Interdiction", "radar_toreno", "Mike Toreno", (d) => g(d, "desert") >= 3),
      story("s55", "Verdant Meadows", "radar_toreno", "Mike Toreno", (d) => g(d, "desert") >= 4),
      story("s56", "N.O.E.", "radar_airyard", "Airstrip", (d) => g(d, "desert") >= 5),
      story("s57", "Stowaway", "radar_airyard", "Airstrip", (d) => g(d, "desert") >= 6),
      story("s58", "Black Project", "radar_thetruth", "The Truth", (d) => g(d, "desert") >= 7),
      story("s59", "Green Goo", "radar_thetruth", "The Truth", (d) => g(d, "desert") >= 8),
      // Las Venturas Casino (var[597], var[598], var[600])
      story("s60", "Fender Ketchup", "radar_triadscasino", "Four Dragons", (d) => g(d, "casino") >= 1),
      story("s61", "Explosive Situation", "radar_triadscasino", "Four Dragons", (d) => g(d, "casino") >= 2),
      story("s62", "You've Had Your Chips", "radar_triadscasino", "Four Dragons", (d) => g(d, "casino") >= 3),
      story("s63", "Don Peyote", "radar_triadscasino", "Four Dragons", (d) => g(d, "casino") >= 4),
      story("s64", "Architectural Espionage", "radar_cash", "Heist", (d) => g(d, "heist") >= 1),
      story("s65", "Key to Her Heart", "radar_cash", "Heist", (d) => g(d, "heist") >= 2),
      story("s66", "Dam and Blast", "radar_cash", "Heist", (d) => g(d, "heist") >= 3 || g(d, "heist3") >= 1),
      story("s67", "Cop Wheels", "radar_cash", "Heist", (d) => g(d, "heist") >= 4),
      story("s68", "Up, Up, and Away!", "radar_cash", "Heist", (d) => g(d, "heist") >= 5),
      story("s69", "Intensive Care", "radar_mafiacasino", "Caligula's", (d) => g(d, "casino") >= 5),
      story("s70", "Misappropriation", "radar_crash1", "C.R.A.S.H.", (d) => g(d, "vcrash") >= 1),
      story("s71", "The Meat Business", "radar_mafiacasino", "Caligula's", (d) => g(d, "casino") >= 6),
      story("s72", "Madd Dogg", "radar_maddog", "Madd Dogg", (d) => g(d, "casino") >= 7),
      story("s73", "Fish in a Barrel", "radar_triadscasino", "Four Dragons", (d) => g(d, "casino") >= 8),
      story("s74", "Freefall", "radar_mafiacasino", "Caligula's", (d) => g(d, "casino") >= 9),
      story("s75", "High Noon", "radar_crash1", "C.R.A.S.H.", (d) => g(d, "vcrash") >= 2),
      story("s76", "Saint Mark's Bistro", "radar_mafiacasino", "Caligula's", (d) => g(d, "casino") >= 10),
      story("s77", "Breaking the Bank at Caligula's", "radar_cash", "Heist", (d) => g(d, "heist") >= 6),
      // Return to Los Santos (var[626], var[627], var[629])
      story("s78", "A Home in the Hills", "radar_triadscasino", "Madd Dogg", (d) => g(d, "mansion") >= 1),
      story("s79", "Vertical Bird", "radar_maddog", "Mike Toreno", (d) => g(d, "mansion") >= 2),
      story("s80", "Home Coming", "radar_maddog", "Madd Dogg", (d) => g(d, "mansion") >= 3),
      story("s81", "Cut Throat Business", "radar_maddog", "Madd Dogg", (d) => g(d, "mansion") >= 4),
      story("s82", "Beat Down on B-Dup", "radar_sweet", "Sweet", (d) => g(d, "grove") >= 1),
      story("s83", "Grove 4 Life", "radar_sweet", "Sweet", (d) => g(d, "grove") >= 2),
      story("s84", "Riot", "radar_maddog", "Madd Dogg", (d) => g(d, "riot") >= 1),
      story("s85", "Los Desperados", "radar_sweet", "Sweet", (d) => g(d, "riot") >= 2),
      story("s86", "End of the Line", "radar_sweet", "Sweet", (d) => g(d, "riot") >= 3),
    ],
  },
  {
    id: "assets",
    title: "Propriedades Comerciais / Assets (3)",
    icon: "radar_propertyg",
    items: [
      { id: "a01", title: "Zero's RC Shop", icon: "radar_zero", giver: "San Fierro", check: (d) => hasPropertyNear(d, -2242, 130, 80) },
      { id: "a02", title: "Wang Cars", icon: "radar_modgarage", giver: "San Fierro", check: (d) => hasPropertyNear(d, -1957, 298, 90) },
      { id: "a03", title: "Verdant Meadows Airstrip", icon: "radar_airyard", giver: "Bone County", check: (d) => hasPropertyNear(d, 415, 2536, 120) || g(d, "desert") >= 4 },
    ],
  },
  {
    id: "assetMissions",
    title: "Missões de Propriedades / Assets (13)",
    icon: "radar_truck",
    items: [
      { id: "am01", title: "Courier Los Santos (4 níveis)", icon: "radar_cash", giver: "Roboi's Food Mart", check: () => null },
      { id: "am02", title: "Courier San Fierro (4 níveis)", icon: "radar_cash", giver: "Hippy Shopper", check: () => null },
      { id: "am03", title: "Courier Las Venturas (4 níveis)", icon: "radar_cash", giver: "Burger Shot", check: () => null },
      { id: "am04", title: "Trucking (8 missões)", icon: "radar_truck", giver: "RS Haul", check: () => null },
      { id: "am05", title: "Valet (5 níveis)", icon: "radar_propertyg", giver: "Vank Hoff Hotel", check: () => null },
      { id: "am06", title: "Quarry (7 missões)", icon: "radar_bulldozer", giver: "Hunter Quarry", check: () => null },
      { id: "am07", title: "Zero's RC Shop — Air Raid", icon: "radar_zero", giver: "Zero", check: (d) => g(d, "zero") >= 1 },
      { id: "am08", title: "Zero's RC Shop — Supply Lines...", icon: "radar_zero", giver: "Zero", check: (d) => g(d, "zero") >= 2 },
      { id: "am09", title: "Zero's RC Shop — New Model Army", icon: "radar_zero", giver: "Zero", check: (d) => g(d, "zero") >= 3 },
      { id: "am10", title: "Wang Cars — Zeroing In", icon: "radar_cesarviapando", giver: "Wang Cars", check: (d) => g(d, "steal") >= 1 },
      { id: "am11", title: "Wang Cars — Test Drive", icon: "radar_cesarviapando", giver: "Wang Cars", check: (d) => g(d, "steal") >= 2 },
      { id: "am12", title: "Wang Cars — Customs Fast Track", icon: "radar_cesarviapando", giver: "Wang Cars", check: (d) => g(d, "steal") >= 3 },
      { id: "am13", title: "Wang Cars — Puncture Wounds", icon: "radar_cesarviapando", giver: "Wang Cars", check: (d) => g(d, "steal") >= 4 },
    ],
  },
  {
    id: "collectibles",
    title: "Conjuntos de Coletáveis (4)",
    icon: "radar_spray",
    items: [
      { id: "c01", title: "100 Gang Tags (Los Santos)", icon: "radar_spray", giver: "Los Santos", check: (d) => (d.completion?.tags_count ?? 0) >= 100 || st(d, "tags_sprayed_stat") >= 100 },
      { id: "c02", title: "50 Snapshots (San Fierro)", icon: "radar_light", giver: "San Fierro", check: (d) => countCollected(d, "snapshot") >= 50 || st(d, "snapshots_stat") >= 50 },
      { id: "c03", title: "50 Horseshoes (Las Venturas)", icon: "radar_cash", giver: "Las Venturas", check: (d) => countCollected(d, "horseshoe") >= 50 || st(d, "horseshoes_stat") >= 50 },
      { id: "c04", title: "50 Oysters (Todo o Mapa)", icon: "radar_boatyard", giver: "San Andreas", check: (d) => countCollected(d, "oyster") >= 50 || st(d, "oysters_stat") >= 50 },
    ],
  },
  {
    id: "vehicleMissions",
    title: "Sub-Missões de Veículos (6)",
    icon: "radar_police",
    items: [
      { id: "v01", title: "Taxi Driver (50 corridas)", icon: "radar_cash", giver: "Táxi", check: (d) => d.taxi_nitro || st(d, "taxi_fares") >= 50 },
      { id: "v02", title: "Firefighter (12 níveis)", icon: "radar_fire", giver: "Bombeiro", check: (d) => d.fireproof || st(d, "firefighter_level") >= 12 },
      { id: "v03", title: "Paramedic (12 níveis)", icon: "radar_hostpital", giver: "Paramédico", check: (d) => d.max_health_cap >= 150 || st(d, "paramedic_level") >= 12 },
      { id: "v04", title: "Vigilante (12 níveis)", icon: "radar_police", giver: "Polícia", check: (d) => d.max_armor_cap >= 150 || st(d, "vigilante_level") >= 12 },
      { id: "v05", title: "Pimping (10 níveis)", icon: "radar_girlfriend", giver: "Broadway", check: (d) => d.pimp_bonus || st(d, "pimping_level") >= 10 },
      { id: "v06", title: "Freight Train (2 níveis)", icon: "radar_truck", giver: "Trem de Carga", check: () => null },
    ],
  },
  {
    id: "bike",
    title: "Desafios de Bike / Moto (3)",
    icon: "radar_race",
    items: [
      { id: "b01", title: "BMX Challenge", icon: "radar_race", giver: "Glen Park, LS", check: () => null },
      { id: "b02", title: "Chiliad Challenge (3 corridas)", icon: "radar_race", giver: "Mount Chiliad", check: () => null },
      { id: "b03", title: "NRG-500 Challenge", icon: "radar_race", giver: "Easter Basin, SF", check: (d) => g(d, "nrg500") >= 1 },
    ],
  },
  {
    id: "races",
    title: "Corridas de Rua e Aéreas (25)",
    icon: "radar_flag",
    items: [
      "Lowrider Race", "Little Loop", "Backroad Wanderer", "City Circuit", "Vinewood", "Freeway",
      "Into the Country", "Badlands A", "Badlands B", "Dirtbike Danger", "Bandito County",
      "Go-Go Karting", "San Fierro Fastlane", "San Fierro Hills", "Country Endurance", "SF to LV",
      "Dam Rider", "Desert Tricks", "LV Ringroad", "World War Ace", "Barnstorming", "Military Service",
      "Chopper Checkpoint", "Whirly Bird Waypoint", "Heli Hell",
    ].map((name, idx) => ({
      id: `r${String(idx + 1).padStart(2, "0")}`,
      title: name,
      icon: idx >= 19 ? "radar_airyard" : "radar_flag",
      giver: idx < 6 ? "Los Santos" : idx < 12 ? "San Fierro" : idx < 19 ? "Las Venturas" : "LV Airport",
      check: (d: SaveGameData) => g(d, `race_${idx}`) >= 1,
    })),
  },
  {
    id: "stadium",
    title: "Eventos de Estádio (4)",
    icon: "radar_race",
    items: [
      { id: "st01", title: "8-Track (Los Santos Forum)", icon: "radar_race", giver: "Los Santos", check: (d) => g(d, "stad_01") >= 1 },
      { id: "st02", title: "Blood Bowl (Corvin Stadium)", icon: "radar_race", giver: "San Fierro", check: () => null },
      { id: "st03", title: "Dirt Track (Blackfield)", icon: "radar_race", giver: "Las Venturas", check: (d) => g(d, "stad_03") >= 1 },
      { id: "st04", title: "Kickstart (Blackfield)", icon: "radar_race", giver: "Las Venturas", check: () => null },
    ],
  },
  {
    id: "weapons",
    title: "Estande de Tiro — Ammu-Nation (4)",
    icon: "radar_ammugun",
    items: [
      { id: "w01", title: "Pistol (3 rodadas)", icon: "radar_ammugun", giver: "Ammu-Nation", check: () => null },
      { id: "w02", title: "Micro SMG (3 rodadas)", icon: "radar_ammugun", giver: "Ammu-Nation", check: () => null },
      { id: "w03", title: "Shotgun (3 rodadas)", icon: "radar_ammugun", giver: "Ammu-Nation", check: () => null },
      { id: "w04", title: "AK-47 (3 rodadas)", icon: "radar_ammugun", giver: "Ammu-Nation", check: () => null },
    ],
  },
  {
    id: "exports",
    title: "Import / Export — Easter Basin (3)",
    icon: "radar_boatyard",
    items: [
      { id: "e01", title: "Lista 1 (10 veículos)", icon: "radar_boatyard", giver: "Easter Basin", check: () => null },
      { id: "e02", title: "Lista 2 (10 veículos)", icon: "radar_boatyard", giver: "Easter Basin", check: () => null },
      { id: "e03", title: "Lista 3 (10 veículos)", icon: "radar_boatyard", giver: "Easter Basin", check: () => null },
    ],
  },
  {
    id: "fighting",
    title: "Estilos de Luta — Academias (3)",
    icon: "radar_gym",
    items: [
      { id: "f01", title: "Boxing (Ganton Gym, LS)", icon: "radar_gym", giver: "Los Santos", check: () => null },
      { id: "f02", title: "Kung Fu / Martial Arts (Cobra, SF)", icon: "radar_gym", giver: "San Fierro", check: () => null },
      { id: "f03", title: "Kickboxing (Below the Belt, LV)", icon: "radar_gym", giver: "Las Venturas", check: () => null },
    ],
  },
  {
    id: "schools",
    title: "Escolas de Veículos (4)",
    icon: "radar_school",
    items: [
      { id: "sc01", title: "Driving School (San Fierro, 12 aulas)", icon: "radar_school", giver: "Doherty, SF", check: () => null },
      { id: "sc02", title: "Boating School (Bayside, 5 aulas)", icon: "radar_boatyard", giver: "Bayside Marina", check: () => null },
      { id: "sc03", title: "Flying School (Verdant Meadows, 10 aulas)", icon: "radar_airyard", giver: "Verdant Meadows", check: (d) => g(d, "desert5") >= 1 || g(d, "desert") >= 5 },
      { id: "sc04", title: "Bike School (Las Venturas, 6 aulas)", icon: "radar_school", giver: "Blackfield, LV", check: () => null },
    ],
  },
  {
    id: "safehouses",
    title: "Casas Compráveis / Safehouses (29)",
    icon: "radar_savegame",
    items: [
      { name: "Willowfield", x: 2459, y: -1690, area: "Los Santos" },
      { name: "Jefferson", x: 2102, y: -1286, area: "Los Santos" },
      { name: "El Corona", x: 1691, y: -2099, area: "Los Santos" },
      { name: "Verona Beach", x: 895, y: -1636, area: "Los Santos" },
      { name: "Santa Maria Beach", x: 318, y: -1770, area: "Los Santos" },
      { name: "Mulholland", x: 1299, y: -799, area: "Los Santos" },
      { name: "Palomino Creek", x: 2231, y: 162, area: "Red County" },
      { name: "Dillimore", x: 785, y: -502, area: "Red County" },
      { name: "Blueberry", x: 251, y: -54, area: "Red County" },
      { name: "Whetstone", x: -1434, y: -1536, area: "Whetstone" },
      { name: "Angel Pine House", x: -2081, y: -2315, area: "Whetstone" },
      { name: "Doherty", x: -2028, y: 156, area: "San Fierro" },
      { name: "Hashbury", x: -2455, y: -135, area: "San Fierro" },
      { name: "Vank Hoff in the Park", x: -2406, y: 332, area: "San Fierro" },
      { name: "Paradiso", x: -2697, y: 817, area: "San Fierro" },
      { name: "Chinatown", x: -2193, y: 710, area: "San Fierro" },
      { name: "Calton Heights", x: -2102, y: 899, area: "San Fierro" },
      { name: "El Quebrados", x: -1527, y: 2639, area: "Tierra Robada" },
      { name: "Las Barrancas", x: -828, y: 1546, area: "Tierra Robada" },
      { name: "Fort Carson", x: -361, y: 1185, area: "Bone County" },
      { name: "Rockshore West", x: 2436, y: 691, area: "Las Venturas" },
      { name: "The Camel's Toe", x: 2221, y: 1285, area: "Las Venturas" },
      { name: "Pirate's in Men's Pants", x: 2000, y: 1524, area: "Las Venturas" },
      { name: "The Clown's Pocket", x: 2237, y: 1838, area: "Las Venturas" },
      { name: "Old Venturas Strip", x: 2362, y: 2167, area: "Las Venturas" },
      { name: "Creek", x: 2823, y: 2407, area: "Las Venturas" },
      { name: "Redsands West", x: 1403, y: 1902, area: "Las Venturas" },
      { name: "Whitewood Estates", x: 937, y: 2011, area: "Las Venturas" },
      { name: "Prickle Pine", x: 1288, y: 2529, area: "Las Venturas" },
    ].map((sh, idx) => ({
      id: `sh${String(idx + 1).padStart(2, "0")}`,
      title: sh.name,
      icon: "radar_propertyg",
      giver: sh.area,
      check: (d: SaveGameData) => hasPropertyNear(d, sh.x, sh.y, 130),
    })),
  },
];
