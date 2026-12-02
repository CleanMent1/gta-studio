import { useEffect, useRef, useState } from "react";
import { User } from "lucide-react";
import {
  isometricThumbRenderer,
  adaptiveThumbBgClass,
  type ThumbResult,
} from "../utils/isometricThumbRenderer";
import type { GxtSpeakerInfo } from "../types/gxtCatalog";

interface GxtSpeakerAvatarProps {
  speaker: GxtSpeakerInfo | null;
  fallbackName?: string;
  size?: number;
  canRender3D?: boolean;
}

function getInitials(name: string): string {
  const parts = name
    .replace(/['"()]/g, "")
    .trim()
    .split(/\s+/)
    .filter(Boolean);
  if (parts.length === 0) return "?";
  if (parts.length === 1) return (parts[0] ?? "?").slice(0, 2).toUpperCase();
  return `${parts[0]?.[0] ?? ""}${parts[parts.length - 1]?.[0] ?? ""}`.toUpperCase();
}

const CLOSEUP_OPTS = {
  angle: "ne" as const,
  lightingMode: "studio" as const,
  wireframe: false,
  framing: "head_closeup" as const,
};

/**
 * Renders a close-up 3D face portrait of a GTA San Andreas character from its real .dff + .txd
 * model in the user's GTA installation (trying cutscene HD model first, then gta3.img fallback).
 * Uses IntersectionObserver so only visible avatars in the script feed trigger 3D rendering.
 */
export function GxtSpeakerAvatar({
  speaker,
  fallbackName,
  size = 44,
  canRender3D = true,
}: GxtSpeakerAvatarProps) {
  const hostRef = useRef<HTMLDivElement>(null);
  const [visible, setVisible] = useState(false);
  const [thumb, setThumb] = useState<ThumbResult | null>(null);
  const [failed, setFailed] = useState(false);

  // Lazy-activate when scrolled into view
  useEffect(() => {
    if (!canRender3D || !speaker) return;
    const el = hostRef.current;
    if (!el) return;

    const obs = new IntersectionObserver(
      (entries) => {
        if (entries.some((e) => e.isIntersecting)) {
          setVisible(true);
          obs.disconnect();
        }
      },
      { rootMargin: "160px" }
    );
    obs.observe(el);
    return () => obs.disconnect();
  }, [canRender3D, speaker?.id]);

  // Request 3D head close-up render (primary model -> fallback model)
  useEffect(() => {
    if (!visible || !canRender3D || !speaker) return;
    let cancelled = false;
    setFailed(false);

    const loadAvatar = async () => {
      try {
        const res = await isometricThumbRenderer.requestThumbnailWithContrast(
          speaker.model,
          speaker.txd,
          CLOSEUP_OPTS,
          1
        );
        if (!cancelled) {
          setThumb(res);
        }
      } catch {
        // Try fallback model (e.g. gta3.img ped model when cutscene.img isn't indexed)
        if (
          speaker.fallback_model &&
          speaker.fallback_model !== speaker.model
        ) {
          try {
            const res2 = await isometricThumbRenderer.requestThumbnailWithContrast(
              speaker.fallback_model,
              speaker.fallback_txd || speaker.fallback_model,
              CLOSEUP_OPTS,
              1
            );
            if (!cancelled) {
              setThumb(res2);
              return;
            }
          } catch {
            // Fall through to initials badge
          }
        }
        if (!cancelled) {
          setFailed(true);
        }
      }
    };

    void loadAvatar();
    return () => {
      cancelled = true;
    };
  }, [visible, canRender3D, speaker?.id, speaker?.model, speaker?.fallback_model]);

  const accentColor = speaker?.color ?? "#71717a";
  const displayName = speaker?.short_name ?? fallbackName ?? "Voz";

  return (
    <div
      ref={hostRef}
      title={speaker ? `${speaker.name} (${speaker.model}.dff)` : displayName}
      style={{
        width: size,
        height: size,
        borderColor: `${accentColor}88`,
      }}
      className={`relative shrink-0 overflow-hidden rounded-full border-2 shadow-sm flex items-center justify-center ${
        thumb
          ? adaptiveThumbBgClass(thumb.bgTone)
          : "bg-zinc-900"
      }`}
    >
      {thumb ? (
        <img
          src={thumb.dataUrl}
          alt={displayName}
          draggable={false}
          className="h-full w-full object-cover scale-110"
        />
      ) : speaker || fallbackName ? (
        <span
          style={{
            color: accentColor,
            backgroundColor: `${accentColor}1a`,
          }}
          className="flex h-full w-full items-center justify-center text-xs font-bold tracking-tight"
        >
          {failed || !canRender3D ? getInitials(displayName) : getInitials(displayName)}
        </span>
      ) : (
        <User className="h-4 w-4 text-zinc-500" />
      )}
    </div>
  );
}
