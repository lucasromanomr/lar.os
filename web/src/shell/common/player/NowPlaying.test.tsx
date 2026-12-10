// @vitest-environment happy-dom
import { fireEvent, render, screen } from "@testing-library/react";
import { act } from "react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { FakeAudio } from "./fakeAudio";
import { MiniPlayer } from "./MiniPlayer";
import { NowPlaying } from "./NowPlaying";
import { getPlayer, playAudio, setAudioFactory, stopPlayer } from "./playerStore";

const album = [
  { path: "Media/Album/01 One.mp3", name: "01 One.mp3" },
  { path: "Media/Album/02 Two.mp3", name: "02 Two.mp3" },
];
let fake: FakeAudio;

beforeEach(() => {
  fake = new FakeAudio();
  setAudioFactory(() => fake as unknown as HTMLAudioElement);
});
afterEach(() => act(() => stopPlayer()));

describe("NowPlaying", () => {
  it("shows nothing while idle", () => {
    const { container } = render(<NowPlaying />);
    expect(container.innerHTML).toBe("");
  });

  it("shows the track and drives the player", () => {
    render(<NowPlaying />);
    act(() => playAudio(album[0]!, album));
    expect(screen.getByText("01 One")).toBeTruthy();
    expect(screen.getByText("Album")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Pause" }));
    expect(getPlayer().playing).toBe(false);
    fireEvent.click(screen.getByRole("button", { name: "Next track" }));
    expect(screen.getByText("02 Two")).toBeTruthy();
    expect(screen.getByRole("button", { name: "Next track" })).toHaveProperty("disabled", true);
    fireEvent.click(screen.getByRole("button", { name: "Stop and close the player" }));
    expect(screen.queryByText("02 Two")).toBeNull();
  });

  it("says when the file cannot be played", () => {
    render(<NowPlaying />);
    act(() => playAudio(album[0]!));
    act(() => void fake.dispatchEvent(new Event("error")));
    expect(screen.getByText("This file can't be played.")).toBeTruthy();
  });
});

describe("MiniPlayer", () => {
  it("plays and pauses from the Dock", () => {
    render(<MiniPlayer />);
    act(() => playAudio(album[0]!, album));
    fireEvent.click(screen.getByRole("button", { name: "Pause" }));
    expect(screen.getByRole("button", { name: "Play" })).toBeTruthy();
  });
});
