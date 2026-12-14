import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";

import type { Credit } from "@flow/components/visualizations/TilesViewer/sources";

import MapCredits, { SHOWN_MS } from "./MapCredits";

const credits: Credit[] = [
  { label: "EOxCloudless", url: "https://cloudless.eox.at", suffix: " by EOX" },
  {
    label: "地理院タイル",
    url: "https://maps.gsi.go.jp/development/ichiran.html",
  },
];

const setup = () =>
  render(
    <div>
      <div data-testid="map" />
      <MapCredits credits={credits} />
    </div>,
  );

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  vi.useRealTimers();
});

describe("MapCredits", () => {
  test("shows the credits in full, then folds them into a button", () => {
    setup();
    expect(screen.getByRole("link", { name: "EOxCloudless" })).toHaveAttribute(
      "href",
      "https://cloudless.eox.at",
    );
    expect(screen.getByText(/by EOX/)).toBeInTheDocument();

    act(() => vi.advanceTimersByTime(SHOWN_MS));
    expect(
      screen.queryByRole("link", { name: "EOxCloudless" }),
    ).not.toBeInTheDocument();
    expect(
      screen.getByRole("button", { name: "Map credits" }),
    ).toBeInTheDocument();
  });

  test("folds them as soon as the map is touched", () => {
    setup();
    fireEvent.pointerDown(screen.getByTestId("map"));
    expect(
      screen.queryByRole("link", { name: "EOxCloudless" }),
    ).not.toBeInTheDocument();
  });

  test("stays open while the credits themselves are used", () => {
    setup();
    fireEvent.pointerDown(screen.getByRole("link", { name: "EOxCloudless" }));
    expect(
      screen.getByRole("link", { name: "EOxCloudless" }),
    ).toBeInTheDocument();
  });

  test("opens every credit in a box from the button, and closes it", () => {
    setup();
    act(() => vi.advanceTimersByTime(SHOWN_MS));

    fireEvent.click(screen.getByRole("button", { name: "Map credits" }));
    const box = screen.getByRole("dialog", { name: "Map credits" });
    expect(box).toHaveTextContent("EOxCloudless by EOX");
    expect(screen.getByRole("link", { name: "地理院タイル" })).toHaveAttribute(
      "href",
      "https://maps.gsi.go.jp/development/ichiran.html",
    );

    fireEvent.keyDown(window, { key: "Escape" });
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Map credits" }));
    fireEvent.click(screen.getByRole("button", { name: "Close" }));
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Map credits" }));
    fireEvent.pointerDown(screen.getByTestId("map"));
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });
});
