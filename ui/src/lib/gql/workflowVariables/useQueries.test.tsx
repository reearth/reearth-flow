import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { act, renderHook } from "@testing-library/react";
import type { ReactNode } from "react";
import { describe, expect, it, vi } from "vitest";

import { ProjectQueryKeys } from "../project/useQueries";

import { ParameterQueryKeys, useQueries } from "./useQueries";

const UpdateWorkflowVariables = vi.fn();
const DeleteWorkflowVariables = vi.fn();
vi.mock("../provider", () => ({
  useGraphQLContext: () => ({
    UpdateWorkflowVariables,
    DeleteWorkflowVariables,
  }),
}));

const setup = () => {
  const queryClient = new QueryClient();
  const keys = {
    params: [ParameterQueryKeys.GetParameters, "p1"],
    project: [ProjectQueryKeys.GetProject, "p1"],
    otherProject: [ProjectQueryKeys.GetProject, "p2"],
    projects: [ProjectQueryKeys.GetWorkspaceProjects, "ws"],
  };
  for (const key of Object.values(keys)) queryClient.setQueryData(key, {});
  const wrapper = ({ children }: { children: ReactNode }) => (
    <QueryClientProvider client={queryClient}>{children}</QueryClientProvider>
  );
  const { result } = renderHook(() => useQueries(), { wrapper });
  const isStale = (key: unknown[]) =>
    queryClient.getQueryState(key)?.isInvalidated;
  return { result, keys, isStale };
};

describe("workflow variable mutations", () => {
  it("refresh the project after a batch save, since it records the last editor", async () => {
    UpdateWorkflowVariables.mockResolvedValue({ updateParameters: [] });
    const { result, keys, isStale } = setup();

    await act(() =>
      result.current.updateMultipleWorkflowVariablesMutation.mutateAsync({
        projectId: "p1",
        deletes: ["v1"],
      }),
    );

    expect(isStale(keys.params)).toBe(true);
    expect(isStale(keys.project)).toBe(true);
    expect(isStale(keys.projects)).toBe(true);
    expect(isStale(keys.otherProject)).toBe(false);
  });

  it("refresh the project after deleting several variables", async () => {
    DeleteWorkflowVariables.mockResolvedValue({ removeParameters: true });
    const { result, keys, isStale } = setup();

    await act(() =>
      result.current.deleteWorkflowVariablesMutation.mutateAsync({
        paramIds: ["v1", "v2"],
        projectId: "p1",
      }),
    );

    expect(isStale(keys.project)).toBe(true);
    expect(isStale(keys.projects)).toBe(true);
  });
});
