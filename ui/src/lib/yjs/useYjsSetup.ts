import { useCallback, useEffect, useRef, useState } from "react";
import type { Awareness } from "y-protocols/awareness";
import { WebsocketProvider } from "y-websocket";
import * as Y from "yjs";

import { config } from "@flow/config";
import { CURSOR_COLORS } from "@flow/global-constants";
import type { YDocMetadataMap, YDocMetadataValue } from "@flow/types";

import { useAuth } from "../auth";
import { useUser } from "../gql";

import { connectionParams } from "./connectionParams";
import { initializeProjectDoc } from "./initializeProjectDoc";
import { reconnectOnProjectLockChange } from "./projectLock";
import type { YWorkflow } from "./types";
import { manageReconnect, type WsConnectionStatus } from "./wsReconnect";

export default ({
  workflowId,
  projectId,
  isProtected,
  shareToken,
}: {
  workflowId?: string;
  projectId?: string;
  isProtected?: boolean;
  shareToken?: string;
}) => {
  const { getAccessToken } = useAuth();
  const getAccessTokenRef = useRef(getAccessToken);
  getAccessTokenRef.current = getAccessToken;

  const [undoManager, setUndoManager] = useState<Y.UndoManager | null>(null);

  const [yDocState, setYDocState] = useState<Y.Doc | null>(null);
  const [isSynced, setIsSynced] = useState(false);
  const [yAwareness, setYAwareness] = useState<Awareness | null>(null);
  const [connectionStatus, setConnectionStatus] =
    useState<WsConnectionStatus>("connecting");
  const retryConnectionRef = useRef<() => void>(() => {});
  const { useGetMe } = useUser();
  const { me } = useGetMe();

  useEffect(() => {
    const yDoc = new Y.Doc();
    const { websocket } = config();
    let yWebSocketProvider: WebsocketProvider | null = null;
    let stopLockReconnect: (() => void) | undefined;
    let stopReconnect: (() => void) | undefined;
    let cancelled = false;

    if (workflowId && websocket && projectId) {
      (async () => {
        const getParams = () =>
          connectionParams({
            isProtected,
            shareToken,
            getAccessToken: () => getAccessTokenRef.current(),
          });
        const params = await getParams().catch(() => ({}));
        if (cancelled) return;

        const roomName = `${projectId}:${workflowId}`;

        yWebSocketProvider = new WebsocketProvider(websocket, roomName, yDoc, {
          params,
        });

        const reconnect = manageReconnect({
          provider: yWebSocketProvider,
          getParams,
          onStatus: setConnectionStatus,
        });
        stopReconnect = reconnect.stop;
        retryConnectionRef.current = reconnect.retry;

        if (
          yWebSocketProvider.awareness &&
          isProtected &&
          !yWebSocketProvider.awareness.getLocalState()?.color
        ) {
          const color =
            CURSOR_COLORS[Math.floor(Math.random() * CURSOR_COLORS.length)];
          yWebSocketProvider.awareness.setLocalStateField("color", color);
          yWebSocketProvider.awareness.setLocalStateField(
            "clientId",
            yWebSocketProvider.awareness.clientID,
          );
          yWebSocketProvider.awareness.setLocalStateField(
            "userName",
            me?.name || "Unknown user",
          );
          yWebSocketProvider.awareness.setLocalStateField(
            "photoURL",
            me?.photoURL,
          );
        }

        setYAwareness(yWebSocketProvider.awareness);
        const docMetadata: YDocMetadataMap =
          yDoc.getMap<YDocMetadataValue>("metadata");

        yWebSocketProvider.on("sync", (synced: boolean) => {
          if (!synced) return;
          initializeProjectDoc(yDoc);
          setIsSynced(true); // Mark as synced
        });

        // When a rollback is in progress, hide the canvas until the fresh
        // state arrives. The sync handler above will set isSynced back to
        // true once the provider reconnects with the rolled-back snapshot.
        // The rolled-back state won't carry the flag, so this only fires once.
        const handleRollbackInProgress = (event: Y.YMapEvent<any>) => {
          if (
            event.changes.keys.has("rollbackInProgress") &&
            docMetadata.get("rollbackInProgress") === true
          ) {
            setIsSynced(false);
          }
        };

        docMetadata.observe(handleRollbackInProgress);

        // A lock change changes what this connection may do, which the server
        // decides when the connection opens.
        stopLockReconnect = reconnectOnProjectLockChange(
          docMetadata,
          yWebSocketProvider,
        );

        yDoc.on("destroy", () => {
          docMetadata.unobserve(handleRollbackInProgress);
        });
      })();
    }

    setYDocState(yDoc);

    // Read-only debugging helper
    Object.defineProperty(window, "yDoc", {
      value: {
        getJSON: () => ({
          workflows: yDoc.getMap("workflows").toJSON(),
          metadata: yDoc.getMap("metadata").toJSON(),
        }),
      },
      writable: false,
      configurable: true,
    });

    return () => {
      cancelled = true;
      stopReconnect?.();
      retryConnectionRef.current = () => {};
      setConnectionStatus("connecting");
      stopLockReconnect?.();
      setIsSynced(false);
      // Clear awareness state before destroying
      if (yWebSocketProvider?.awareness) {
        yWebSocketProvider?.awareness.setLocalState(null);
      }
      yWebSocketProvider?.destroy();
      setYAwareness(null);
    };
  }, [projectId, workflowId, isProtected, shareToken, me]);

  const retryConnection = useCallback(() => retryConnectionRef.current(), []);

  const currentUserClientId = yDocState?.clientID;

  const yWorkflows = yDocState?.getMap<YWorkflow>("workflows");

  const undoTrackerActionWrapper = (
    callback: () => void,
    originPrepend?: string,
  ) => {
    const origin = originPrepend
      ? `${originPrepend}-${yDocState?.clientID}`
      : yDocState?.clientID;
    yDocState?.transact(callback, origin);
  };

  useEffect(() => {
    if (yWorkflows) {
      const manager = new Y.UndoManager(yWorkflows, {
        trackedOrigins: new Set([currentUserClientId]), // Only track local changes
        captureTimeout: 200, // default is 500. 200ms is a good balance between performance and user experience
      });
      setUndoManager(manager);

      return () => {
        manager.destroy(); // Clean up UndoManager on component unmount
        setUndoManager(null);
      };
    }
  }, [yWorkflows, currentUserClientId]);

  const observedMapsRef = useRef(new WeakSet());

  function recursivelyTrackSharedType(sharedType?: Y.Map<any>): void {
    if (!sharedType) return;
    if (observedMapsRef.current.has(sharedType)) return;
    observedMapsRef.current.add(sharedType);

    undoManager?.addToScope([sharedType]);

    if (sharedType instanceof Y.Map) {
      sharedType.forEach((value: any) => {
        if (value instanceof Y.Map) {
          recursivelyTrackSharedType(value);
        }
      });

      sharedType.observe((event: Y.YMapEvent<any>) => {
        event.changes.keys.forEach((change: any, key: string) => {
          if (change.action === "add" || change.action === "update") {
            const newValue: any = sharedType.get(key);
            if (newValue instanceof Y.Map) {
              recursivelyTrackSharedType(newValue);
            }
          }
        });
      });
    }
  }

  // Start the recursive tracking
  recursivelyTrackSharedType(yWorkflows);

  return {
    yWorkflows,
    isSynced,
    undoManager,
    undoTrackerActionWrapper,
    yDocState,
    yAwareness,
    connectionStatus,
    retryConnection,
  };
};
