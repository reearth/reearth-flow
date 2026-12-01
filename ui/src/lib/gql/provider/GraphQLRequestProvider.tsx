import { GraphQLClient } from "graphql-request";
import type { ReactNode } from "react";
import { createContext, useState, useEffect, useContext, useRef } from "react";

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

export const useGraphQLContext = () => useContext(GraphQLContext);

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

  useEffect(() => {
    if (graphQLSdk) return;

    const getAuthHeaders = async (): Promise<Record<string, string>> => {
      if (isMockMode) return { authorization: "Bearer mock-token" };
      const getToken = getAccessTokenRef.current;
      if (!getToken) return {};
      return { authorization: `Bearer ${await getToken()}` };
    };

    const graphQLClient = new GraphQLClient(endpoint, {
      requestMiddleware: requestMiddleware(getAuthHeaders),
    });

    const sdk = getSdk(graphQLClient);
    setGraphQLClient(graphQLClient);
    setGraphQLSdk(sdk);
  }, [graphQLSdk, endpoint, setGraphQLSdk, isMockMode]);

  return graphQLSdk ? (
    <GraphQLContext.Provider value={graphQLSdk}>
      <GraphQLClientContext.Provider value={graphQLClient}>
        {children}
      </GraphQLClientContext.Provider>
    </GraphQLContext.Provider>
  ) : null;
};
