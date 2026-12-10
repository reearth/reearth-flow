import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import { ProjectFormFields } from "./ProjectFormFields";
import useProjectForm from "./useProjectForm";

vi.mock("@flow/lib/gql", () => ({
  useProject: () => ({
    useCheckProjectAlias: () => ({
      availability: undefined,
      errorMessage: undefined,
    }),
  }),
  useWorkspace: () => ({
    useGetWorkspacePolicy: (workspaceId: string) => ({
      policy: { workspaceId, canCreatePrivateProject: true },
    }),
  }),
}));

const Harness: React.FC = () => {
  const form = useProjectForm({ workspaceId: "ws" });
  return <ProjectFormFields form={form} />;
};

describe("ProjectFormFields", () => {
  it("fills the alias as the name is typed", () => {
    render(<Harness />);
    const name = screen.getByLabelText("Project Name");
    const alias = screen.getByLabelText("Alias");

    fireEvent.change(name, { target: { value: "Tokyo roads" } });
    expect(alias).toHaveValue("Tokyo-roads");
    fireEvent.change(name, { target: { value: "Tokyoroads" } });
    expect(alias).toHaveValue("Tokyoroads");
  });

  it("turns a space typed into the alias into a dash", () => {
    render(<Harness />);
    const alias = screen.getByLabelText("Alias");

    fireEvent.change(alias, { target: { value: "my alias" } });
    expect(alias).toHaveValue("my-alias");
  });

  it("counts the alias's characters and flags one that is too long", () => {
    render(<Harness />);
    const alias = screen.getByLabelText("Alias");
    expect(screen.getByText("0 / 32")).toBeInTheDocument();

    fireEvent.change(alias, { target: { value: "roads" } });
    expect(screen.getByText("5 / 32")).not.toHaveClass("text-destructive");
    expect(alias).not.toHaveAttribute("aria-invalid", "true");

    fireEvent.change(alias, { target: { value: "a".repeat(33) } });
    expect(alias).toHaveValue("a".repeat(33));
    expect(screen.getByText("33 / 32")).toHaveClass("text-destructive");
    expect(alias).toHaveAttribute("aria-invalid", "true");
  });

  it("marks the alias required and describes it by its count and hint", () => {
    render(<Harness />);
    const alias = screen.getByLabelText("Alias");
    expect(alias).toHaveAttribute("aria-required", "true");
    expect(alias).toHaveAccessibleDescription(
      /^0 \/ 32 Required\. Filled in from the project name/,
    );
  });

  it("picks a visibility from anywhere on its card", () => {
    render(<Harness />);
    const publicRadio = screen.getByRole("radio", { name: /^Public/ });
    const privateRadio = screen.getByRole("radio", { name: /^Private/ });
    expect(publicRadio).toBeChecked();

    fireEvent.click(
      screen.getByText("Only members of the workspace can see it."),
    );
    expect(privateRadio).toBeChecked();
    expect(publicRadio).not.toBeChecked();
  });
});
