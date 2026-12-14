import type { HandleProps } from "@xyflow/react";
import {
  Handle,
  getConnectedEdges,
  useEdgesStore,
  useNodeId,
  useNodesStore,
} from "@xyflow/react";
import { memo, useMemo } from "react";

import { isExistingConnection } from "@flow/lib/reactFlow/utils";

type Props = Omit<HandleProps, "isConnectable"> & {
  className?: string;
  isConnectable?: number;
};

const CustomHandle: React.FC<Props> = ({ className, ...props }) => {
  const nodeLookup = useNodesStore((s) => s.nodeLookup);
  const edges = useEdgesStore((s) => s.edges);
  const nodeId = useNodeId();
  const isValidConnection = useMemo(() => isExistingConnection(edges), [edges]);
  const isHandleConnectable = useMemo(() => {
    if (nodeId && props.isConnectable) {
      const node = nodeLookup.get(nodeId);
      if (!node) return false;
      const connectedEdges = getConnectedEdges([node], edges);

      return connectedEdges.length < props.isConnectable;
    }
  }, [nodeLookup, edges, nodeId, props.isConnectable]);

  return (
    <Handle
      {...props}
      isValidConnection={isValidConnection}
      isConnectable={isHandleConnectable}
      className={`h-full border-none bg-transparent ${className}`}
    />
  );
};

export default memo(CustomHandle);
