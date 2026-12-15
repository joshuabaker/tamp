import { api } from "../api";
import { DropArrow, DropOutline } from "../icons";
import { showListMenu } from "../rowMenu";

export function EmptyState({ dropping }: { dropping: boolean }) {
  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: right-click only opens the native menu
    <div
      className="empty"
      data-tauri-drag-region
      onContextMenu={(e) => {
        e.preventDefault();
        showListMenu();
      }}
    >
      <button
        type="button"
        className={dropping ? "drop active" : "drop"}
        aria-label="Add videos or folders"
        onClick={() => api.chooseFiles()}
      >
        <DropOutline />
        <DropArrow />
      </button>
    </div>
  );
}
