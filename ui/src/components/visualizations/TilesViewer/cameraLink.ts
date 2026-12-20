import type { CameraState } from "@navaramap/three";

/** How a map takes part in a link: by reading and setting its camera. */
export type LinkedCamera = {
  get: () => CameraState | undefined;
  set: (camera: CameraState) => void;
};

export type CameraLinkMember = {
  /** Makes this map the one the others follow, as when the user moves it. */
  lead: () => void;
  /** Call once a frame: a leading map that moved passes its camera on. */
  tick: () => void;
  leave: () => void;
};

/**
 * Keeps several maps looking at the same place. The map the user last moved
 * leads, and the others follow it while the link is enabled.
 */
export type CameraLink = {
  /** Join once the map has placed its camera, so it can seed others. */
  join: (camera: LinkedCamera) => CameraLinkMember;
  /** A camera for a new map to start from, when the link is on. */
  seed: () => CameraState | undefined;
  setEnabled: (enabled: boolean) => void;
};

const sameCamera = (a: CameraState, b: CameraState) =>
  a.lng === b.lng &&
  a.lat === b.lat &&
  a.height === b.height &&
  a.heading === b.heading &&
  a.pitch === b.pitch &&
  a.roll === b.roll &&
  a.fov === b.fov;

export function createCameraLink(): CameraLink {
  const members = new Set<LinkedCamera>();
  let leader: LinkedCamera | null = null;
  let sent: CameraState | null = null;
  let enabled = true;

  return {
    setEnabled(next) {
      enabled = next;
      // Followers catch up with the leader on its next frame.
      sent = null;
    },
    seed() {
      if (!enabled) return undefined;
      return (leader ?? members.values().next().value)?.get();
    },
    join(camera) {
      members.add(camera);
      return {
        lead() {
          if (leader === camera) return;
          leader = camera;
          sent = null;
        },
        tick() {
          if (!enabled || leader !== camera) return;
          const current = camera.get();
          if (!current || (sent && sameCamera(sent, current))) return;
          sent = { ...current };
          for (const other of members) {
            if (other !== camera) other.set(current);
          }
        },
        leave() {
          members.delete(camera);
          if (leader === camera) {
            leader = null;
            sent = null;
          }
        },
      };
    },
  };
}
