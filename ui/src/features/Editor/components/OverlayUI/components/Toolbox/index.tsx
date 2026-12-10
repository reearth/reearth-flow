import {
  ArrowArcLeftIcon,
  ArrowArcRightIcon,
  DatabaseIcon,
  DiscIcon,
  GraphIcon,
  LayoutIcon,
  LightningIcon,
  NoteIcon,
  RectangleDashedIcon,
} from "@phosphor-icons/react";
import { useReactFlow } from "@xyflow/react";
import { memo } from "react";
import type { DragEvent, ReactNode } from "react";
import { createRoot } from "react-dom/client";

import { IconButton } from "@flow/components";
import { useIsReadOnly } from "@flow/features/Editor/editorContext";
import { useT } from "@flow/lib/i18n";
import { buildNewCanvasNode } from "@flow/lib/reactFlow/buildNewCanvasNode";
import { actionNodeTypes } from "@flow/types";
import type { Node, NodeType, ActionNodeType } from "@flow/types";

import type { XYPosition } from "../ActionPickerDialog";

type BreakItem = { id: "break" };

type ToolboxItem<T> = {
  id: T;
  name: string;
  icon: React.ReactNode;
  disabled?: boolean;
  onClick?: () => void;
};

type Tool = ToolboxItem<NodeType> | BreakItem;

type CanvasAction = "layout" | "undo" | "redo";
type Action = ToolboxItem<CanvasAction> | BreakItem;

type Props = {
  canUndo: boolean;
  canRedo: boolean;
  isMainWorkflow: boolean;
  orientation?: "horizontal" | "vertical";
  showLayoutOptions: boolean;
  /** Shown beside the layout button; used only in the vertical orientation. */
  layoutPanel?: ReactNode;
  onRedo: () => void;
  onUndo: () => void;
  onLayoutChange: () => void;
  onNodesAdd?: (nodes: Node[]) => void;
  onWorkflowAdd?: (position?: XYPosition) => Promise<void>;
  onNodePickerOpen?: (
    position: XYPosition,
    nodeType?: ActionNodeType,
    isMainWorkflow?: boolean,
  ) => void;
};

const Toolbox: React.FC<Props> = ({
  canUndo,
  canRedo,
  isMainWorkflow,
  orientation = "horizontal",
  showLayoutOptions,
  layoutPanel,
  onRedo,
  onUndo,
  onLayoutChange,
  onNodesAdd,
  onWorkflowAdd,
  onNodePickerOpen,
}) => {
  const t = useT();
  const { screenToFlowPosition } = useReactFlow();
  const isDisabled = useIsReadOnly();
  const isVertical = orientation === "vertical";
  const tooltipPosition = isVertical ? "right" : "bottom";
  const separatorClass = isVertical
    ? "mx-1 self-stretch border-t"
    : "my-1 border-r";
  const availableTools: Tool[] = [
    {
      id: "reader" as const,
      name: t("Reader"),
      icon: <DatabaseIcon weight="thin" size={16} />,
      disabled: !isMainWorkflow || isDisabled,
    },
    {
      id: "transformer" as const,
      name: t("Transformer"),
      icon: <LightningIcon weight="thin" size={16} />,
      disabled: isDisabled,
    },
    {
      id: "writer" as const,
      name: t("Writer"),
      icon: <DiscIcon weight="thin" size={16} />,
      disabled: !isMainWorkflow || isDisabled,
    },
    {
      id: "note" as const,
      name: t("Note"),
      icon: <NoteIcon weight="thin" size={16} />,
      disabled: isDisabled,
    },
    {
      id: "batch" as const,
      name: t("Batch"),
      icon: (
        <RectangleDashedIcon
          className="fill-orange-400"
          weight="thin"
          size={16}
        />
      ),
      disabled: isDisabled,
    },
    {
      id: "subworkflow" as const,
      name: t("Subworkflow"),
      icon: <GraphIcon weight="thin" size={16} />,
      disabled: isDisabled,
    },
  ];

  const availableActions: Action[] = [
    {
      id: "layout",
      name: t("Auto layout"),
      icon: <LayoutIcon weight="thin" size={16} />,
      onClick: onLayoutChange,
      disabled: isDisabled,
    },
    { id: "break" },
    {
      id: "undo",
      name: t("Undo last action"),
      icon: <ArrowArcLeftIcon weight="thin" size={16} />,
      disabled: !canUndo || isDisabled,
      onClick: onUndo,
    },
    {
      id: "redo",
      name: t("Redo action"),
      icon: <ArrowArcRightIcon weight="thin" size={16} />,
      disabled: !canRedo || isDisabled,
      onClick: onRedo,
    },
  ];

  const handleDoubleClick = async (
    event: React.MouseEvent<HTMLButtonElement>,
    nodeType: NodeType,
  ) => {
    event.preventDefault();
    const getCenter = screenToFlowPosition({
      x: window.innerWidth / 2,
      y: window.innerHeight / 2,
    });
    if (nodeType === "subworkflow") {
      try {
        await onWorkflowAdd?.(getCenter);
      } catch (e) {
        console.error("Failed to add subworkflow:", e);
      }
    } else if (actionNodeTypes.includes(nodeType as ActionNodeType)) {
      onNodePickerOpen?.(getCenter, nodeType as ActionNodeType, isMainWorkflow);
    } else {
      const officialName =
        nodeType === "batch"
          ? t("Batch")
          : nodeType === "note"
            ? t("Note")
            : nodeType;

      const newNode = await buildNewCanvasNode({
        position: getCenter,
        type: nodeType,
        officialName,
      });

      if (!newNode) return;

      onNodesAdd?.([newNode]);
    }
  };

  const onDragStart = (
    event: DragEvent<HTMLButtonElement>,
    nodeType: NodeType,
  ) => {
    event.dataTransfer.setData("application/reactflow", nodeType);
    event.dataTransfer.effectAllowed = "move";
    const dragPreviewContainer = document.createElement("div");
    dragPreviewContainer.style.position = "absolute";
    dragPreviewContainer.style.top = "-1000px"; // Move it offscreen to hide it

    const root = createRoot(dragPreviewContainer);
    root.render(
      <div className="rounded bg-secondary">
        <div
          className={`
          flex h-8 w-18 justify-center rounded align-middle
          ${
            nodeType === "reader"
              ? "bg-node-reader/60"
              : nodeType === "writer"
                ? "bg-node-writer/60"
                : nodeType === "subworkflow"
                  ? "bg-node-entrance"
                  : nodeType === "note" || nodeType === "batch"
                    ? "bg-primary"
                    : "bg-node-transformer/60"
          }`}>
          {nodeType === "reader" ? (
            <DatabaseIcon className="self-center" />
          ) : nodeType === "writer" ? (
            <DiscIcon className="self-center" />
          ) : nodeType === "subworkflow" ? (
            <GraphIcon className="self-center" />
          ) : nodeType === "batch" ? (
            <RectangleDashedIcon className="self-center" />
          ) : nodeType === "note" ? (
            <NoteIcon className="self-center" />
          ) : (
            <LightningIcon className="self-center" />
          )}
        </div>
      </div>,
    );

    document.body.appendChild(dragPreviewContainer);
    event.dataTransfer.setDragImage(dragPreviewContainer, 10, 10);

    // Clean up the container after the drag starts
    setTimeout(() => {
      root.unmount();
      document.body.removeChild(dragPreviewContainer);
    }, 0);
  };

  return (
    <div
      className={`self-start rounded-xl border bg-secondary/70 p-1 shadow-md shadow-[black]/10 backdrop-blur-xs dark:shadow-secondary ${isMainWorkflow ? "border-border dark:border-primary" : "border-node-subworkflow"}`}>
      <div
        className={`flex rounded-md transition-all ${isVertical ? "flex-col items-center gap-1.5" : "gap-2"}`}>
        {availableTools.map((tool, idx) =>
          tool.id === "break" ? (
            <div key={tool.id + idx} className={separatorClass} />
          ) : (
            <div key={tool.id} className="self-center rounded-md bg-secondary">
              <IconButton
                className={`dndnode-${tool.id} ${isVertical ? "size-10" : "h-8 w-18"} cursor-grab text-white backdrop-blur-xs ${
                  tool.id === "reader"
                    ? "bg-node-reader hover:bg-node-reader/80 hover:text-white dark:bg-node-reader/60 dark:hover:bg-node-reader/80"
                    : tool.id === "writer"
                      ? "bg-node-writer hover:bg-node-writer/80 hover:text-white dark:bg-node-writer/60 dark:hover:bg-node-writer/80"
                      : tool.id === "subworkflow"
                        ? "bg-node-subworkflow/90 hover:bg-node-subworkflow/80 hover:text-white  dark:bg-node-subworkflow/60 dark:hover:bg-node-subworkflow/80"
                        : tool.id === "batch" || tool.id === "note"
                          ? "bg-zinc-600 hover:bg-zinc-700/80 hover:text-white dark:bg-primary/60 dark:hover:bg-primary/80"
                          : "bg-node-transformer hover:bg-node-transformer/80 hover:text-white dark:bg-node-transformer/60 dark:hover:bg-node-transformer/80"
                }`}
                tooltipPosition={tooltipPosition}
                tooltipOffset={4}
                showArrow
                tooltipText={tool.name}
                icon={tool.icon}
                onDoubleClick={(e) => handleDoubleClick?.(e, tool.id)}
                onDragStart={(event) => onDragStart(event, tool.id)}
                draggable
                disabled={tool.disabled}
              />
            </div>
          ),
        )}
        <div className={separatorClass} />
        {availableActions.map((action, idx) => {
          if (action.id === "break") {
            return <div key={action.id + idx} className={separatorClass} />;
          }
          const button = (
            <IconButton
              key={action.id}
              className={`h-8 w-10 gap-0 rounded-[4px] hover:bg-primary/60 ${action.id === "layout" && showLayoutOptions ? "bg-primary/60" : ""}`}
              tooltipPosition={tooltipPosition}
              tooltipText={action.name}
              tooltipOffset={4}
              showArrow
              icon={action.icon}
              disabled={action.disabled}
              onClick={action.onClick}
            />
          );
          if (action.id !== "layout" || !isVertical || !layoutPanel) {
            return button;
          }
          return (
            <div key={action.id} className="relative">
              {button}
              <div className="absolute top-1/2 left-full z-10 ml-3 -translate-y-1/2">
                {layoutPanel}
              </div>
            </div>
          );
        })}
      </div>
    </div>
  );
};

export default memo(Toolbox);
