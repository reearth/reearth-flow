import { describe, expect, it, vi } from "vitest";

import { createOrbitLink } from "./orbitLink";
import type { OrbitPose } from "./orbitLink";

const pose: OrbitPose = { position: [1, 2, 3], target: [0, 0, 0] };

describe("createOrbitLink", () => {
  it("passes the leading viewer's pose to the others", () => {
    const link = createOrbitLink();
    const applyA = vi.fn();
    const applyB = vi.fn();
    const a = link.join(applyA);
    link.join(applyB);

    a.lead();
    a.moved(pose);

    expect(applyB).toHaveBeenCalledWith(pose);
    expect(applyA).not.toHaveBeenCalled();
  });

  it("ignores moves from a viewer that is not leading, such as a follower updating", () => {
    const link = createOrbitLink();
    const applyA = vi.fn();
    const a = link.join(applyA);
    const b = link.join(vi.fn());

    a.lead();
    b.moved(pose);

    expect(applyA).not.toHaveBeenCalled();
  });

  it("stops passing poses to a viewer that left", () => {
    const link = createOrbitLink();
    const applyB = vi.fn();
    const a = link.join(vi.fn());
    link.join(applyB).leave();

    a.lead();
    a.moved(pose);

    expect(applyB).not.toHaveBeenCalled();
  });
});
