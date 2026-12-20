import { act, renderHook, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

/* A fake store: what the cloud holds, what was saved, and the sync channel. */
const store = vi.hoisted(() => ({ cloud: null, local: null, cloudSaves: [], localSaves: [], push: null }));
vi.mock("../store.js", () => ({
  loadLocal: () => store.local,
  saveLocal: (s) => store.localSaves.push(s),
  loadCloud: async () => {
    if (store.cloud instanceof Error) throw store.cloud;
    return store.cloud;
  },
  saveCloud: (_uid, s) => store.cloudSaves.push(s),
  subscribeCloud: (_uid, cb) => { store.push = cb; return () => { store.push = null; }; },
}));
const { useWorkspace } = await import("./useWorkspace.js");

const node = (id, title) => ({ id, parentId: null, title, done: false });

beforeEach(() => {
  Object.assign(store, { cloud: null, local: null, cloudSaves: [], localSaves: [], push: null });
});
afterEach(() => vi.useRealTimers());

async function mount(userId, opts) {
  const r = renderHook(() => useWorkspace(userId, opts));
  await waitFor(() => expect(r.result.current.loaded).toBe(true));
  return r;
}

describe("useWorkspace", () => {
  it("signed in: loads the cloud copy and does not write it back", async () => {
    store.cloud = { nodes: [node("c", "From cloud")] };
    store.local = { nodes: [node("l", "From device")] };
    const onHydrate = vi.fn();
    const { result } = await mount("u1", { onHydrate });
    expect(result.current.nodes.map((n) => n.title)).toEqual(["From cloud"]);
    expect(onHydrate).toHaveBeenCalledWith(store.cloud);
    await new Promise((r) => setTimeout(r, 600));
    expect(store.cloudSaves).toEqual([]);
    expect(store.localSaves).toEqual([]);
  });

  it("a new account starts from this device's data, without demo history", async () => {
    store.local = { nodes: [node("l", "Mine")], habitLog: { "2026-01-01": { x: true } }, demoHabits: true };
    await mount("u1");
    expect(store.cloudSaves).toHaveLength(1);
    expect(store.cloudSaves[0]).toMatchObject({ habitLog: {}, demoHabits: false });
    expect(store.cloudSaves[0].nodes[0].title).toBe("Mine");
  });

  it("a failed cloud load uses this device's copy and does not overwrite the cloud", async () => {
    store.cloud = new Error("Cannot reach the server.");
    store.local = { nodes: [node("l", "From device")] };
    const { result } = await mount("u1");
    expect(result.current.nodes.map((n) => n.title)).toEqual(["From device"]);
    await new Promise((r) => setTimeout(r, 600));
    expect(store.cloudSaves).toEqual([]);
  });

  it("saves 500 ms after the last change, to the device and the cloud", async () => {
    const { result } = await mount("u1");
    vi.useFakeTimers();
    act(() => result.current.setDistractions([{ id: "d1", text: "a" }]));
    act(() => vi.advanceTimersByTime(300));
    act(() => result.current.setDistractions([{ id: "d1", text: "a" }, { id: "d2", text: "b" }]));
    act(() => vi.advanceTimersByTime(499));
    expect(store.localSaves).toHaveLength(0);
    act(() => vi.advanceTimersByTime(1));
    expect(store.localSaves).toHaveLength(1);
    expect(store.cloudSaves.at(-1).distractions).toHaveLength(2);
  });

  it("signed out: saves to the device only and does not subscribe", async () => {
    const { result } = await mount(null);
    expect(store.push).toBe(null);
    vi.useFakeTimers();
    act(() => result.current.setDark(true));
    act(() => vi.advanceTimersByTime(500));
    expect(store.localSaves.at(-1).dark).toBe(true);
    expect(store.cloudSaves).toEqual([]);
  });

  it("a change from another device replaces the state and is not saved back", async () => {
    const { result } = await mount("u1");
    vi.useFakeTimers();
    act(() => store.push({ nodes: [node("r", "Remote")], dark: true }));
    expect(result.current.nodes[0].title).toBe("Remote");
    expect(result.current.dark).toBe(true);
    act(() => vi.advanceTimersByTime(1000));
    expect(store.cloudSaves).toEqual([]);
  });

  it("undo and redo restore snapshots and report the jump", async () => {
    const onHistoryJump = vi.fn();
    store.local = { nodes: [node("a", "A")] };
    const { result } = await mount(null, { onHistoryJump });
    act(() => result.current.snapshot("rename"));
    act(() => result.current.setNodes([node("a", "B")]));
    expect(result.current.undoLabel).toBe("rename");

    act(() => result.current.undo());
    expect(result.current.nodes[0].title).toBe("A");
    expect(result.current.undoLabel).toBe(null);
    expect(result.current.canRedo).toBe(true);

    act(() => result.current.redo());
    expect(result.current.nodes[0].title).toBe("B");
    expect(result.current.undoLabel).toBe("rename");
    expect(onHistoryJump).toHaveBeenCalledTimes(2);
  });

  it("keeps at most 50 undo steps", async () => {
    const { result } = await mount(null);
    for (let i = 0; i < 60; i++) {
      act(() => result.current.snapshot(`s${i}`));
      act(() => result.current.setNodes([node("a", `t${i}`)]));
    }
    let n = 0;
    while (result.current.undoLabel) { act(() => result.current.undo()); n++; }
    expect(n).toBe(50);
  });
});
