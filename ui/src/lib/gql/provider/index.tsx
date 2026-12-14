import { GraphQLRequestProvider } from "./GraphQLRequestProvider";
import { TanStackQueryProvider } from "./TanStackQueryProvider";

export { useGraphQLContext, useGraphQLClient } from "./GraphQLRequestProvider";

const GraphQLProvider = ({
  getAccessToken,
  children,
}: {
  getAccessToken?: () => Promise<string>;
  children?: React.ReactNode;
}) => {
  return (
    <TanStackQueryProvider>
      <GraphQLRequestProvider getAccessToken={getAccessToken}>
        {children}
      </GraphQLRequestProvider>
    </TanStackQueryProvider>
  );
};

export { GraphQLProvider };
