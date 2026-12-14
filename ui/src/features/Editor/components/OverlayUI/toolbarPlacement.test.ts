import { describe, expect, it } from "vitest";

import { getToolbarOrientation } from "./toolbarPlacement";

const base = {
  homebarWidth: 400,
  toolbarWidth: 640,
  actionBarWidth: 230,
};

describe("getToolbarOrientation", () => {
  it("stays horizontal when the toolbar clears both corner bars", () => {
    expect(getToolbarOrientation({ ...base, containerWidth: 1600 })).toBe(
      "horizontal",
    );
  });

  it("goes vertical when the centred toolbar would reach the Homebar", () => {
    expect(getToolbarOrientation({ ...base, containerWidth: 1400 })).toBe(
      "vertical",
    );
  });

  it("stays horizontal at exactly the minimum clearance", () => {
    // (1472 - 640) / 2 = 416 = 8 + 400 + 8
    expect(getToolbarOrientation({ ...base, containerWidth: 1472 })).toBe(
      "horizontal",
    );
    expect(getToolbarOrientation({ ...base, containerWidth: 1471 })).toBe(
      "vertical",
    );
  });

  it("uses the action bar when it is wider than the Homebar", () => {
    const widths = { ...base, homebarWidth: 300, actionBarWidth: 500 };
    // (1672 - 640) / 2 = 516 = 8 + 500 + 8
    expect(getToolbarOrientation({ ...widths, containerWidth: 1672 })).toBe(
      "horizontal",
    );
    expect(getToolbarOrientation({ ...widths, containerWidth: 1671 })).toBe(
      "vertical",
    );
  });
});
