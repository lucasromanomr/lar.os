import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { FakeAudio } from "./fakeAudio";
import { currentTrack, getPlayer, next, playAudio, previous, setAudioFactory, stopPlayer, togglePlay } from "./playerStore";

const a = { path: "Music/a.mp3", name: "a.mp3" };
const b = { path: "Music/b.mp3", name: "b.mp3" };
let fake: FakeAudio;

beforeEach(() => {
  fake = new FakeAudio();
  setAudioFactory(() => fake as unknown as HTMLAudioElement);
});
afterEach(() => stopPlayer());

describe("player store", () => {
  it("plays the picked track from the server, inline, with its folder queued", () => {
    playAudio(b, [a, b]);
    expect(fake.src).toBe("/api/v1/files/download?path=Music%2Fb.mp3&inline=1");
    expect(getPlayer()).toMatchObject({ index: 1, playing: true });
    expect(currentTrack(getPlayer())).toEqual(b);
  });

  it("moves on when a track ends and stops after the last", () => {
    playAudio(a, [a, b]);
    fake.dispatchEvent(new Event("ended"));
    expect(currentTrack(getPlayer())).toEqual(b);
    fake.dispatchEvent(new Event("ended"));
    expect(getPlayer()).toMatchObject({ index: 1, playing: false, currentTime: 0 });
  });

  it("restarts the track on previous after a few seconds, else steps back", () => {
    playAudio(b, [a, b]);
    fake.currentTime = 30;
    previous();
    expect(getPlayer()).toMatchObject({ index: 1, currentTime: 0 });
    previous();
    expect(getPlayer().index).toBe(0);
  });

  it("toggles pause and play", () => {
    playAudio(a);
    togglePlay();
    expect(getPlayer().playing).toBe(false);
    togglePlay();
    expect(getPlayer().playing).toBe(true);
  });

  it("marks a broken file and forgets everything on stop", () => {
    playAudio(a, [a, b]);
    fake.dispatchEvent(new Event("error"));
    expect(getPlayer()).toMatchObject({ failed: true, playing: false });
    stopPlayer();
    expect(getPlayer().queue).toEqual([]);
    expect(fake.src).toBe("");
  });

  it("keeps the paused state when autoplay is refused", async () => {
    fake.play = () => Promise.reject(new Error("NotAllowedError"));
    playAudio(a);
    await Promise.resolve();
    expect(getPlayer().playing).toBe(false);
    next();
    expect(getPlayer().index).toBe(0);
  });
});
