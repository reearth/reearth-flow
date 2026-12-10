import { useEffect, useRef, useState } from "react";

import { getToolbarOrientation } from "./toolbarPlacement";
import type { ToolbarOrientation } from "./toolbarPlacement";

export default () => {
  const containerRef = useRef<HTMLDivElement>(null);
  const homebarRef = useRef<HTMLDivElement>(null);
  const toolbarRef = useRef<HTMLDivElement>(null);
  const actionBarRef = useRef<HTMLDivElement>(null);
  // The vertical toolbar has a different width, so the horizontal width is
  // kept from the last time the toolbar was horizontal.
  const horizontalToolbarWidth = useRef(0);
  const [orientation, setOrientation] =
    useState<ToolbarOrientation>("horizontal");

  useEffect(() => {
    const container = containerRef.current;
    const homebar = homebarRef.current;
    const actionBar = actionBarRef.current;
    if (!container || !homebar || !actionBar) return;

    const update = () => {
      const toolbar = toolbarRef.current;
      if (toolbar?.dataset.orientation === "horizontal") {
        horizontalToolbarWidth.current = toolbar.offsetWidth;
      }
      setOrientation(
        getToolbarOrientation({
          containerWidth: container.clientWidth,
          homebarWidth: homebar.offsetWidth,
          toolbarWidth: horizontalToolbarWidth.current,
          actionBarWidth: actionBar.offsetWidth,
        }),
      );
    };

    const observer = new ResizeObserver(update);
    observer.observe(container);
    observer.observe(homebar);
    observer.observe(actionBar);
    return () => observer.disconnect();
  }, []);

  return {
    containerRef,
    homebarRef,
    toolbarRef,
    actionBarRef,
    toolbarOrientation: orientation,
  };
};
