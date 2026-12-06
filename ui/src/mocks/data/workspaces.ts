import type { WorkspaceFragment } from "@flow/lib/gql/__gen__/graphql";

export const mockWorkspaces: WorkspaceFragment[] = [
  {
    id: "workspace-1",
    name: "Personal Workspace",
    alias: "personal",
    personal: true,
    metadata: { photoURL: null },
    members: [
      {
        userId: "user-1",
        role: "owner",
        user: null,
      },
    ],
  },
  {
    id: "workspace-2",
    name: "Development Team",
    alias: "development-team",
    personal: false,
    metadata: { photoURL: null },
    members: [
      {
        userId: "user-1",
        role: "owner",
        user: null,
      },
      {
        userId: "user-2",
        role: "maintainer",
        user: null,
      },
      {
        userId: "user-3",
        role: "writer",
        user: null,
      },
    ],
  },
  {
    id: "workspace-3",
    name: "Analytics Project",
    alias: "analytics-project",
    personal: false,
    metadata: { photoURL: null },
    members: [
      {
        userId: "user-4",
        role: "owner",
        user: null,
      },
      {
        userId: "user-1",
        role: "maintainer",
        user: null,
      },
      {
        userId: "user-5",
        role: "reader",
        user: null,
      },
    ],
  },
  {
    id: "workspace-4",
    name: "Design Studio",
    alias: "design-studio",
    personal: false,
    metadata: { photoURL: null },
    members: [
      {
        userId: "user-3",
        role: "owner",
        user: null,
      },
      {
        userId: "user-2",
        role: "writer",
        user: null,
      },
    ],
  },
  {
    id: "workspace-5",
    name: "Restricted Team",
    alias: "restricted-team",
    personal: false,
    metadata: { photoURL: null },
    members: [
      {
        userId: "user-1",
        role: "owner",
        user: null,
      },
    ],
  },
];

// Team workspaces whose policy does not allow private projects, which Flow does
// not let users work in when a dashboard is configured.
export const mockRestrictedWorkspaceIds = new Set(["workspace-5"]);
