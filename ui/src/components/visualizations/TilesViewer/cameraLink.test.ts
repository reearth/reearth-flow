import type { CameraState } from "@navaramap/three";
import { describe, expect, it } from "vitest";

import { createCameraLink } from "./cameraLink";

const at = (lng: number): CameraState => ({
  lng,
  lat: 35,
  height: 1000,
  heading: 0,
  pitch: -45,
  roll: 0,
  fov: 60,
});

// A map whose camera the test moves by hand.
const fakeMap = (start: CameraState) => {
  const map = { camera: start, sets: 0 };
  return {
    map,
    camera: {
      get: () => map.camera,
      set: (camera: CameraState) => {
        map.camera = camera;
        map.sets++;
      },
    },
  };
};

describe("createCameraLink", () => {
  it("moves the other maps to where the leading map looks", () => {
    const link = createCameraLink();
    const a = fakeMap(at(139));
    const b = fakeMap(at(0));
    const memberA = link.join(a.camera);
    link.join(b.camera);

    memberA.lead();
    a.map.camera = at(140);
    memberA.tick();

    expect(b.map.camera).toEqual(at(140));
  });

  it("does nothing for a map that is not leading", () => {
    const link = createCameraLink();
    const a = fakeMap(at(139));
    const b = fakeMap(at(0));
    const memberA = link.join(a.camera);
    const memberB = link.join(b.camera);

    memberA.lead();
    memberB.tick();

    expect(a.map.sets).toBe(0);
  });

  it("passes a camera on only when it changed", () => {
    const link = createCameraLink();
    const a = fakeMap(at(139));
    const b = fakeMap(at(0));
    const memberA = link.join(a.camera);
    link.join(b.camera);

    memberA.lead();
    memberA.tick();
    memberA.tick();

    expect(b.map.sets).toBe(1);
  });

  it("stops following while disabled, and catches up once enabled", () => {
    const link = createCameraLink();
    const a = fakeMap(at(139));
    const b = fakeMap(at(0));
    const memberA = link.join(a.camera);
    link.join(b.camera);
    memberA.lead();

    link.setEnabled(false);
    a.map.camera = at(141);
    memberA.tick();
    expect(b.map.camera).toEqual(at(0));

    link.setEnabled(true);
    memberA.tick();
    expect(b.map.camera).toEqual(at(141));
  });

  it("seeds a new map with the leading map's camera", () => {
    const link = createCameraLink();
    link.join(fakeMap(at(0)).camera);
    link.join(fakeMap(at(139)).camera).lead();

    expect(link.seed()).toEqual(at(139));
  });

  it("seeds from any joined map when none leads", () => {
    const link = createCameraLink();
    link.join(fakeMap(at(139)).camera);

    expect(link.seed()).toEqual(at(139));
  });

  it("seeds nothing when empty or disabled", () => {
    const link = createCameraLink();
    expect(link.seed()).toBeUndefined();

    link.join(fakeMap(at(139)).camera);
    link.setEnabled(false);
    expect(link.seed()).toBeUndefined();
  });

  it("forgets a map once it leaves", () => {
    const link = createCameraLink();
    const a = fakeMap(at(139));
    const b = fakeMap(at(0));
    const memberA = link.join(a.camera);
    const memberB = link.join(b.camera);

    memberB.leave();
    memberA.lead();
    a.map.camera = at(142);
    memberA.tick();

    expect(b.map.sets).toBe(0);
  });
});
