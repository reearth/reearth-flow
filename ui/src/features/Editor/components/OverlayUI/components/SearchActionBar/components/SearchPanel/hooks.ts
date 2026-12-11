import type { NodeChange } from "@xyflow/react";
import { useReactFlow } from "@xyflow/react";
import { useMemo, useCallback, useState, useRef } from "react";

import { DEFAULT_ENTRY_GRAPH_ID } from "@flow/global-constants";
import { useDoubleClick } from "@flow/hooks";
import { useFuzzySearch } from "@flow/lib/fuzzySearch";
import type { FuzzySearchKeys } from "@flow/lib/fuzzySearch";
import { useWorkflowVariables } from "@flow/lib/gql";
import { useT } from "@flow/lib/i18n";
import { getNodeCenter } from "@flow/lib/reactFlow";
import type { AppFilterFn } from "@flow/lib/table/features";
import { useCurrentProject } from "@flow/stores";
import type { Node, Workflow } from "@flow/types";
import { buildWorkflowParentMap, getWorkflowLineage } from "@flow/utils";

export type SearchNodeResult = {
  id: string;
  displayName: string; // customName || officialName
  officialName: string;
  customName?: string;
  workflowId: string;
  workflowName: string;
  workflowPath: string;
  isMainWorkflow: boolean;
  nodeType: string;
  content?: string;
  params?: Record<string, any>;
};

const NODE_NAME_SEARCH_KEYS: FuzzySearchKeys<SearchNodeResult> = [
  "displayName",
  "officialName",
];

const keepAllRows: AppFilterFn<SearchNodeResult> = () => true;

const checkParamsContainWorkflowVariableNames = (
  params: Record<string, any> | undefined,
  variableNames: string[],
): boolean => {
  if (!params || variableNames.length === 0) return false;

  const checkValue = (value: any): boolean => {
    if (typeof value === "string") {
      return variableNames.some((variableName) => {
        const patterns = [
          new RegExp(`env\\.get\\(["']${variableName}["']\\)`, "i"),
          new RegExp(`env\\.get\\(['"]${variableName}['"]\\)`, "i"),
        ];
        return patterns.some((pattern) => pattern.test(value));
      });
    } else if (Array.isArray(value)) {
      return value.some((item) => checkValue(item));
    } else if (value !== null && typeof value === "object") {
      return Object.values(value).some((val) => checkValue(val));
    }
    return false;
  };

  return checkValue(params);
};

export default ({
  rawWorkflows,
  currentWorkflowId,
  onNodesChange,
  onWorkflowOpen,
}: {
  rawWorkflows: Workflow[];
  currentWorkflowId: string;
  onNodesChange?: (changes: NodeChange<Node>[]) => void;
  onWorkflowOpen: (id: string) => void;
}) => {
  const t = useT();
  const { setCenter, getInternalNode } = useReactFlow();
  const prevSelectedNodeIdRef = useRef<string | null>(null);
  const [selectedNodeId, setSelectedNodeId] = useState<string | null>(null);
  const [searchTerm, setSearchTerm] = useState<string>("");
  const [currentProject] = useCurrentProject();
  const { useGetWorkflowVariables } = useWorkflowVariables();
  const { workflowVariables } = useGetWorkflowVariables(
    currentProject?.id ?? "",
  );

  const actionTypes = useMemo(() => {
    return [
      {
        value: "all",
        label: t("All Actions"),
      },
      {
        value: "reader",
        label: t("Readers"),
      },
      {
        value: "transformer",
        label: t("Transformers"),
      },
      {
        value: "writer",
        label: t("Writers"),
      },
      {
        value: "subworkflow",
        label: t("Subworkflows"),
      },
      {
        value: "note",
        label: t("Notes"),
      },
      {
        value: "batch",
        label: t("Batches"),
      },
    ];
  }, [t]);

  const [currentActionTypeFilter, setCurrentActionTypeFilter] = useState("all");
  const [currentWorkflowFilter, setCurrentWorkflowFilter] = useState("all");

  // Nested subworkflows are often named alike, so results and the workflow
  // filter name each workflow by its full path rather than its name alone.
  const workflowPaths = useMemo(() => {
    const parentMap = buildWorkflowParentMap(rawWorkflows);
    const names = new Map(
      rawWorkflows.map((wf) => [wf.id, wf.name || "Unnamed Workflow"]),
    );
    return new Map(
      rawWorkflows.map((wf) => [
        wf.id,
        getWorkflowLineage(parentMap, wf.id)
          .map((id) => names.get(id))
          .filter(Boolean)
          .join(" › "),
      ]),
    );
  }, [rawWorkflows]);

  const allNodes: SearchNodeResult[] = useMemo(() => {
    return rawWorkflows.flatMap((workflow) =>
      (workflow.nodes || []).map((node) => ({
        id: node.id,
        displayName:
          node.data.customizations?.customName || node.data.officialName,
        officialName: node.data.officialName,
        customName: node.data.customizations?.customName,
        workflowId: workflow.id,
        workflowName: workflow.name || "Unnamed Workflow",
        workflowPath: workflowPaths.get(workflow.id) ?? "",
        isMainWorkflow: workflow.id === DEFAULT_ENTRY_GRAPH_ID,
        nodeType: node.type || "default",
        content: node.data.customizations?.content,
        params: node.data.params,
      })),
    );
  }, [rawWorkflows, workflowPaths]);

  const workflows = useMemo(
    () => [
      {
        value: "all",
        label: t("All Workflows"),
      },
      ...rawWorkflows
        .map((wf) => ({
          value: wf.id,
          label: workflowPaths.get(wf.id) || wf.name || "Unnamed Workflow",
        }))
        .sort((a, b) =>
          a.value === DEFAULT_ENTRY_GRAPH_ID
            ? -1
            : b.value === DEFAULT_ENTRY_GRAPH_ID
              ? 1
              : a.label.localeCompare(b.label),
        ),
    ],
    [rawWorkflows, workflowPaths, t],
  );

  const filteredNodes: SearchNodeResult[] = useMemo(() => {
    return allNodes.filter((node) => {
      const matchesActionType =
        currentActionTypeFilter === "all" ||
        node.nodeType === currentActionTypeFilter;
      const matchesWorkflow =
        currentWorkflowFilter === "all" ||
        node.workflowId === currentWorkflowFilter;
      return matchesActionType && matchesWorkflow;
    });
  }, [allNodes, currentActionTypeFilter, currentWorkflowFilter]);

  const handleNavigateToNode = useCallback(
    (node: SearchNodeResult) => {
      // Update selected node state
      setSelectedNodeId(node.id);

      if (node.workflowId !== currentWorkflowId) {
        onWorkflowOpen(node.workflowId);
      }
      setTimeout(
        () => {
          const reactFlowNode = getInternalNode(node.id);
          if (reactFlowNode) {
            const { x, y } = getNodeCenter(reactFlowNode);
            setCenter(x, y, { zoom: 1.1, duration: 300 });
            if (
              prevSelectedNodeIdRef.current &&
              prevSelectedNodeIdRef.current !== node.id
            ) {
              onNodesChange?.([
                {
                  type: "select",
                  id: prevSelectedNodeIdRef.current,
                  selected: false,
                },
              ]);
            }
            onNodesChange?.([
              {
                type: "select",
                id: reactFlowNode.id,
                selected: true,
              },
            ]);
            prevSelectedNodeIdRef.current = node.id;
          }
        },
        node.workflowId !== currentWorkflowId ? 100 : 0,
      );
    },
    [
      currentWorkflowId,
      onWorkflowOpen,
      getInternalNode,
      setCenter,
      onNodesChange,
    ],
  );

  const handleSingleClick = useCallback(
    (node?: SearchNodeResult) => {
      if (!node) return;
      setSelectedNodeId(node.id);
      if (
        prevSelectedNodeIdRef.current &&
        prevSelectedNodeIdRef.current !== node.id
      ) {
        onNodesChange?.([
          {
            type: "select",
            id: prevSelectedNodeIdRef.current,
            selected: false,
          },
        ]);
      }
      onNodesChange?.([
        {
          type: "select",
          id: node.id,
          selected: true,
        },
      ]);
      prevSelectedNodeIdRef.current = node.id;
    },
    [onNodesChange],
  );

  const handleDoubleClick = useCallback(
    (node?: SearchNodeResult) => {
      if (!node) return;
      handleNavigateToNode(node);
    },
    [handleNavigateToNode],
  );

  const [handleRowClick, handleRowDoubleClick] = useDoubleClick(
    handleSingleClick,
    handleDoubleClick,
    50,
  );

  const variableNames = useMemo(
    () =>
      workflowVariables?.map((variable) => variable.name.toLowerCase()) ?? [],
    [workflowVariables],
  );


  const nameMatches = useFuzzySearch(
    filteredNodes,
    searchTerm,
    NODE_NAME_SEARCH_KEYS,
  );

  const searchResults: SearchNodeResult[] = useMemo(() => {
    const q = searchTerm.trim().toLowerCase();
    if (!q) return filteredNodes;

    const matchedVariableNames = variableNames.filter((name) =>
      name.includes(q),
    );
    const nameMatchIds = new Set(nameMatches.map((node) => node.id));
    const exactMatches = filteredNodes.filter(
      (node) =>
        !nameMatchIds.has(node.id) &&
        (node.id.toLowerCase().includes(q) ||
          (node.content ?? "").toLowerCase().includes(q) ||
          (matchedVariableNames.length > 0 &&
            checkParamsContainWorkflowVariableNames(
              node.params,
              matchedVariableNames,
            ))),
    );
    return [...nameMatches, ...exactMatches];
  }, [searchTerm, filteredNodes, nameMatches, variableNames]);

  return {
    searchResults,
    selectedNodeId,
    searchTerm,
    currentActionTypeFilter,
    currentWorkflowFilter,
    actionTypes,
    workflows,
    keepAllRows,
    setSearchTerm,
    setCurrentActionTypeFilter,
    setCurrentWorkflowFilter,
    handleRowClick,
    handleRowDoubleClick,
  };
};
