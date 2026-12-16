import { beforeEach, describe, expect, it } from "vitest";
import { useStore } from "./store";
import { item, snapshot } from "./test/fixtures";

describe("store", () => {
  beforeEach(() =>
    useStore.setState({
      snapshot: null,
      selected: [],
      anchor: null,
      cursor: null,
    }),
  );

  it("ignores a snapshot older than the one shown", () => {
    const older = snapshot({ running: true });
    const newer = snapshot({ running: false });
    useStore.getState().setSnapshot(newer);
    useStore.getState().setSnapshot(older);
    expect(useStore.getState().snapshot?.running).toBe(false);
  });

  it("keeps the selection in list order and drops removed videos", () => {
    const { setSnapshot, selectAll, toggle } = useStore.getState();
    setSnapshot(snapshot({ items: [item(1), item(2), item(3)] }));
    toggle(3);
    toggle(1);
    expect(useStore.getState().selected).toEqual([1, 3]);
    setSnapshot(snapshot({ items: [item(3), item(2)] }));
    expect(useStore.getState()).toMatchObject({
      selected: [3],
      anchor: null,
      cursor: null,
    });
    selectAll();
    expect(useStore.getState().selected).toEqual([3, 2]);
  });
});
