export type ToolbarOrientation = "horizontal" | "vertical";

// Matches the top-2 / left-2 / right-2 insets of the overlay corners.
const EDGE_MARGIN = 8;
const MIN_CLEARANCE = 8;

type Widths = {
  containerWidth: number;
  homebarWidth: number;
  toolbarWidth: number;
  actionBarWidth: number;
};

/**
 * The toolbar stays centered while it clears the wider of the two corner bars
 * on both sides; otherwise it stacks vertically under the Homebar.
 */
export const getToolbarOrientation = ({
  containerWidth,
  homebarWidth,
  toolbarWidth,
  actionBarWidth,
}: Widths): ToolbarOrientation => {
  const sideRoom = (containerWidth - toolbarWidth) / 2;
  const needed =
    EDGE_MARGIN + Math.max(homebarWidth, actionBarWidth) + MIN_CLEARANCE;
  return sideRoom >= needed ? "horizontal" : "vertical";
};
