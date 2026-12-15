import { beforeEach, describe, expect, it } from "vitest";
import { useStore } from "./store";
import { snapshot } from "./test/fixtures";

describe("store", () => {
  beforeEach(() => useStore.setState({ snapshot: null, selectedId: null }));

  it("ignores a snapshot older than the one shown", () => {
    const older = snapshot({ running: true });
    const newer = snapshot({ running: false });
    useStore.getState().setSnapshot(newer);
    useStore.getState().setSnapshot(older);
    expect(useStore.getState().snapshot?.running).toBe(false);
  });
});
