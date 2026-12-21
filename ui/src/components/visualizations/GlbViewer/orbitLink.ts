/** Where a viewer's camera is and what it orbits, in the model's space. */
export type OrbitPose = {
  position: [number, number, number];
  target: [number, number, number];
};

export type OrbitLinkMember = {
  /** Makes this viewer the one the others follow, as when the user grabs it. */
  lead: () => void;
  /** Passes the viewer's new pose on, when it is the one leading. */
  moved: (pose: OrbitPose) => void;
  leave: () => void;
};

/**
 * Keeps several model viewers looking at their models from the same place.
 * The viewer the user last grabbed leads, and the others follow it. A viewer
 * that joins keeps its own framing until the leader next moves.
 */
export type OrbitLink = {
  join: (apply: (pose: OrbitPose) => void) => OrbitLinkMember;
};

export function createOrbitLink(): OrbitLink {
  const members = new Set<(pose: OrbitPose) => void>();
  let leader: ((pose: OrbitPose) => void) | null = null;

  return {
    join(apply) {
      members.add(apply);
      return {
        lead() {
          leader = apply;
        },
        moved(pose) {
          if (leader !== apply) return;
          for (const other of members) {
            if (other !== apply) other(pose);
          }
        },
        leave() {
          members.delete(apply);
          if (leader === apply) leader = null;
        },
      };
    },
  };
}
