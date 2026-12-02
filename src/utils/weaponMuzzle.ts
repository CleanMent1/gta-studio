import type * as THREE from "three";
import { WEAPON_MUZZLE_TEXTURE } from "../types/director";

/**
 * Hide the muzzle flash (`muzzle_texture4`, the `gunflash` part every GTA SA weapon DFF carries) on a
 * built model, so weapons render as they look in the hand when not firing.
 * Returns how many meshes were hidden.
 */
export function hideWeaponMuzzleFlash(root: THREE.Object3D): number {
  let hidden = 0;
  root.traverse((o) => {
    if (o.userData.textureName === WEAPON_MUZZLE_TEXTURE && o.visible) {
      o.visible = false;
      hidden++;
    }
  });
  return hidden;
}
