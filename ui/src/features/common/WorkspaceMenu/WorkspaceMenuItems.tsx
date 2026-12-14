import { ArrowUpRightIcon, PlusIcon } from "@phosphor-icons/react";
import { useNavigate } from "@tanstack/react-router";

import {
  Avatar,
  AvatarFallback,
  AvatarImage,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuSub,
  DropdownMenuSubContent,
  DropdownMenuSubTrigger,
  ScrollArea,
} from "@flow/components";
import {
  menuGroupLabelClass,
  menuRowClass,
} from "@flow/features/common/ThemeLanguageMenu";
import { useRestrictedWorkspaces } from "@flow/hooks";
import { useUser, useWorkspace } from "@flow/lib/gql";
import { useT } from "@flow/lib/i18n";
import { roleOf, usePermissions, useRoleLabel } from "@flow/lib/permissions";
import { cn } from "@flow/lib/utils";
import { useCurrentWorkspace } from "@flow/stores";
import type { Workspace } from "@flow/types";
import {
  dashboardNewWorkspaceUrl,
  dashboardWorkspaceMembersUrl,
  dashboardWorkspaceSettingsUrl,
  openLinkInNewTab,
} from "@flow/utils";

const WorkspaceAvatar: React.FC<{
  workspace?: Pick<Workspace, "name" | "personal" | "photoURL">;
}> = ({ workspace }) => {
  const shape = workspace?.personal ? "rounded-full" : "rounded-md";
  return (
    <Avatar className={cn("size-6", shape)}>
      {workspace?.photoURL && (
        <AvatarImage src={workspace.photoURL} alt={workspace.name} />
      )}
      <AvatarFallback
        className={cn(
          "bg-foreground/15 text-xs font-normal text-foreground",
          shape,
        )}>
        {workspace?.name.charAt(0).toUpperCase() || "?"}
      </AvatarFallback>
    </Avatar>
  );
};

const WorkspaceName: React.FC<{ name?: string; detail?: string }> = ({
  name,
  detail,
}) => (
  <div className="flex min-w-0 flex-1 flex-col">
    <p className="-mb-0.5 truncate">{name}</p>
    {detail && (
      <p className="truncate text-xs leading-4 text-muted-foreground">
        {detail}
      </p>
    )}
  </div>
);

type Props = {
  onNewWorkspace: () => void;
  onWorkspaceSelect?: (workspace: Workspace) => void;
};

const WorkspaceMenuItems: React.FC<Props> = ({
  onNewWorkspace,
  onWorkspaceSelect,
}) => {
  const t = useT();
  const [currentWorkspace] = useCurrentWorkspace();
  const { viewMembers } = usePermissions();
  const roleLabel = useRoleLabel();
  const { useGetMe } = useUser();
  const { me } = useGetMe();
  const { useGetWorkspaces } = useWorkspace();
  const navigate = useNavigate();
  const { workspaces: rawWorkspaces } = useGetWorkspaces();

  const personalWorkspace = rawWorkspaces?.find(
    (workspace) => workspace.personal,
  );
  const workspaces = rawWorkspaces?.filter((rw) => !rw.personal);

  const { restrictedWorkspaceIds } = useRestrictedWorkspaces(rawWorkspaces);
  // With a dashboard configured, workspaces and their settings live there.
  const externalNewWorkspaceUrl = dashboardNewWorkspaceUrl();
  const alias = currentWorkspace?.alias;
  const externalSettingsUrl = alias
    ? dashboardWorkspaceSettingsUrl(alias)
    : undefined;
  const externalMembersUrl = alias
    ? dashboardWorkspaceMembersUrl(alias)
    : undefined;

  // A personal workspace has no members to manage in the Dashboard.
  const showMembers = !(externalMembersUrl && currentWorkspace?.personal);

  const handleWorkspaceChange = (workspace: Workspace) => {
    if (onWorkspaceSelect) {
      onWorkspaceSelect(workspace);
      return;
    }
    const route = window.location.pathname;
    navigate({
      to: route.replace(currentWorkspace?.id as string, workspace.id),
    });
  };

  const handleSettingsOpen = (tab: "general" | "members") => {
    const externalUrl =
      tab === "general" ? externalSettingsUrl : externalMembersUrl;
    if (externalUrl) {
      openLinkInNewTab(externalUrl)();
      return;
    }
    navigate({ to: `/workspaces/${currentWorkspace?.id}/settings/${tab}` });
  };

  const renderWorkspaceItem = (workspace: Workspace) => {
    const isRestricted = restrictedWorkspaceIds.has(workspace.id);
    return (
      <DropdownMenuItem
        key={workspace.id}
        disabled={isRestricted}
        className={`gap-2 rounded-md px-4 py-[5px] font-light ${currentWorkspace?.id === workspace.id ? "bg-accent" : ""}`}
        onClick={() => handleWorkspaceChange(workspace)}>
        <WorkspaceAvatar workspace={workspace} />
        <WorkspaceName
          name={workspace.name}
          detail={
            isRestricted
              ? t("Not available")
              : roleLabel(roleOf(workspace, me?.id))
          }
        />
      </DropdownMenuItem>
    );
  };

  return (
    <>
      <DropdownMenuLabel className={menuGroupLabelClass}>
        {t("Workspace")}
      </DropdownMenuLabel>
      <DropdownMenuSub>
        <DropdownMenuSubTrigger className="gap-2 rounded-md px-4 py-[5px] font-light [&>svg:last-child]:text-muted-foreground">
          <WorkspaceAvatar workspace={currentWorkspace} />
          <WorkspaceName
            name={currentWorkspace?.name}
            detail={roleLabel(roleOf(currentWorkspace, me?.id))}
          />
        </DropdownMenuSubTrigger>
        <DropdownMenuSubContent className="flex w-[230px] flex-col gap-0.5 rounded-lg">
          {personalWorkspace && (
            <>
              <DropdownMenuLabel className={menuGroupLabelClass}>
                {t("Personal Workspace")}
              </DropdownMenuLabel>
              {renderWorkspaceItem(personalWorkspace)}
            </>
          )}
          {!!workspaces?.length && (
            <>
              <DropdownMenuLabel className={menuGroupLabelClass}>
                {t("Team Workspaces")}
              </DropdownMenuLabel>
              <ScrollArea>
                <div className="flex max-h-[40vh] flex-col gap-0.5">
                  {workspaces.map(renderWorkspaceItem)}
                </div>
              </ScrollArea>
            </>
          )}
          <DropdownMenuSeparator className="mx-0 my-0" />
          <DropdownMenuItem
            className={`${menuRowClass} gap-2`}
            onClick={onNewWorkspace}>
            <PlusIcon weight="light" />
            <p className="flex-1 truncate">{t("New Workspace")}</p>
            {externalNewWorkspaceUrl && <ArrowUpRightIcon weight="light" />}
          </DropdownMenuItem>
        </DropdownMenuSubContent>
      </DropdownMenuSub>
      {viewMembers && (
        <DropdownMenuItem
          className={menuRowClass}
          onClick={() => handleSettingsOpen("general")}>
          <p className="flex-1 truncate">{t("Workspace Settings")}</p>
          {externalSettingsUrl && <ArrowUpRightIcon weight="light" />}
        </DropdownMenuItem>
      )}
      {viewMembers && showMembers && (
        <DropdownMenuItem
          className={menuRowClass}
          onClick={() => handleSettingsOpen("members")}>
          <p className="flex-1 truncate">{t("Members")}</p>
          {externalMembersUrl && <ArrowUpRightIcon weight="light" />}
        </DropdownMenuItem>
      )}
    </>
  );
};

export { WorkspaceAvatar, WorkspaceMenuItems };
