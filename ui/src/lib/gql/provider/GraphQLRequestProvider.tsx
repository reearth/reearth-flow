import { GraphQLClient } from "graphql-request";
import type { ReactNode } from "react";
import {
  createContext,
  useCallback,
  useMemo,
  useState,
  useEffect,
  useContext,
  useRef,
} from "react";

import { config } from "@flow/config";

import type { Sdk } from "../__gen__/plugins/graphql-request";
import { getSdk } from "../__gen__/plugins/graphql-request";

import { requestMiddleware } from "./GraphQLRequestMiddleware";

const GraphQLContext = createContext<Sdk | undefined>(undefined);

/**
 * The same client the SDK is built on, for the rare query whose shape is not
 * known at build time and so cannot be generated — see `nodeDiagnosticsBatch`,
 * which aliases one field per node id.
 */
const GraphQLClientContext = createContext<GraphQLClient | undefined>(
  undefined,
);

export type GraphQLTransport = {
  endpoint: string;
  /** Resolves headers with a fresh access token for each request. */
  getAuthHeaders: () => Promise<Record<string, string>>;
};

/**
 * What a request sent outside the SDK needs to reach the API as the signed-in
 * user — see `postGraphQLWithProgress`, which uploads through XHR for progress.
 */
const GraphQLTransportContext = createContext<GraphQLTransport | undefined>(
  undefined,
);

export const useGraphQLContext = () => useContext(GraphQLContext);

export const useGraphQLTransport = () => useContext(GraphQLTransportContext);

export const useGraphQLClient = () => useContext(GraphQLClientContext);

export const GraphQLRequestProvider = ({
  getAccessToken,
  children,
}: {
  getAccessToken?: () => Promise<string>;
  children?: ReactNode;
}) => {
  const getAccessTokenRef = useRef(getAccessToken);
  getAccessTokenRef.current = getAccessToken;

  const [graphQLSdk, setGraphQLSdk] = useState<Sdk | undefined>();
  const [graphQLClient, setGraphQLClient] = useState<
    GraphQLClient | undefined
  >();

  const isMockMode = config().mockEnabled;
  const endpoint = isMockMode
    ? `${window.location.origin}/api/graphql`
    : `${config().api}/api/graphql`;

  const getAuthHeaders = useCallback(async (): Promise<
    Record<string, string>
  > => {
    if (isMockMode) return { authorization: "Bearer mock-token" };
    const getToken = getAccessTokenRef.current;
    if (!getToken) return {};
    return { authorization: `Bearer ${await getToken()}` };
  }, [isMockMode]);

  const transport = useMemo(
    () => ({ endpoint, getAuthHeaders }),
    [endpoint, getAuthHeaders],
  );

  useEffect(() => {
    if (graphQLSdk) return;

    const graphQLClient = new GraphQLClient(endpoint, {
      requestMiddleware: requestMiddleware(getAuthHeaders),
    });

    const sdk = getSdk(graphQLClient);
    setGraphQLClient(graphQLClient);
    setGraphQLSdk(sdk);
  }, [graphQLSdk, endpoint, setGraphQLSdk, getAuthHeaders]);

  return graphQLSdk ? (
    <GraphQLContext.Provider value={graphQLSdk}>
      <GraphQLClientContext.Provider value={graphQLClient}>
        <GraphQLTransportContext.Provider value={transport}>
          {children}
        </GraphQLTransportContext.Provider>
      </GraphQLClientContext.Provider>
    </GraphQLContext.Provider>
  ) : null;
};
