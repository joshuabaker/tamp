import { openUrl } from "@tauri-apps/plugin-opener";
import type { ReactNode } from "react";
import { api } from "../api";
import {
  DEFAULT_PATTERN,
  qualityOptions,
  saveOptions,
  skipOptions,
  speedOptions,
  subfolderOptions,
} from "../format";
import { WarningIcon } from "../icons";
import type { Settings } from "../types";
import { Dropdown, NumberInput, TextInput, Toggle } from "./Controls";

function SettingRow({
  label,
  help,
  labelFor,
  toggle,
  stacked,
  children,
}: {
  label: string;
  help: ReactNode;
  labelFor?: string;
  toggle?: boolean;
  /** Control under the label at full width, for long values. */
  stacked?: boolean;
  children: ReactNode;
}) {
  const className = ["srow", toggle && "srow-toggle", stacked && "srow-stacked"]
    .filter(Boolean)
    .join(" ");
  return (
    <div className={className}>
      <div className="lab">
        {labelFor ? (
          <label htmlFor={labelFor}>
            <b>{label}</b>
          </label>
        ) : (
          <b>{label}</b>
        )}
        <span>{help}</span>
      </div>
      <div className="ctl">{children}</div>
    </div>
  );
}

/** The app's Settings, shown in their own window. `busy` is true while
 * videos are compressing. */
export function SettingsView({
  settings,
  busy,
  notificationsBlocked,
}: {
  settings: Settings;
  busy: boolean;
  /** Notifications are turned off for Tamp in System Settings. */
  notificationsBlocked: boolean;
}) {
  const update = (patch: Partial<Settings>) =>
    api.setSettings({ ...settings, ...patch });

  return (
    <main className="settings">
      <div className="settings-body">
        {busy && (
          <div className="notice" role="status">
            <WarningIcon />
            <b>Videos are compressing</b>
            <p>
              Changes apply to videos still waiting, not to ones being
              compressed or already done.
            </p>
          </div>
        )}
        <SettingRow
          label="Quality"
          help="How closely the new file matches the original."
        >
          <Dropdown
            label="Quality"
            value={settings.quality}
            options={qualityOptions}
            onChange={(quality) => update({ quality })}
          />
        </SettingRow>
        {settings.quality === "custom" && (
          <SettingRow
            label="Target VMAF"
            labelFor="vmaf"
            help={
              <>
                Netflix’s video quality score.{" "}
                <a
                  href="https://github.com/Netflix/vmaf"
                  onClick={(e) => {
                    e.preventDefault();
                    openUrl("https://github.com/Netflix/vmaf");
                  }}
                >
                  Read more
                </a>
              </>
            }
          >
            <NumberInput
              id="vmaf"
              value={settings.customVmaf}
              min={70}
              max={99}
              onChange={(customVmaf) => update({ customVmaf })}
            />
          </SettingRow>
        )}
        <SettingRow
          label="Encoder speed"
          help="Slower speeds make smaller files at the same quality, but take longer."
        >
          <Dropdown
            label="Encoder speed"
            value={settings.encoderSpeed}
            options={speedOptions}
            onChange={(encoderSpeed) => update({ encoderSpeed })}
          />
        </SettingRow>
        <SettingRow
          label="Skip small savings"
          help="Leave a video alone if compressing it would save less than this."
        >
          <Dropdown
            label="Skip small savings"
            value={settings.skipCustom ? "custom" : settings.skipBelow}
            options={skipOptions}
            onChange={(choice) =>
              choice === "custom"
                ? update({
                    skipCustom: true,
                    // Start from the percentage chosen before, if any.
                    customSkipPercent:
                      settings.skipBelow > 0 ? settings.skipBelow : 10,
                  })
                : update({ skipCustom: false, skipBelow: choice })
            }
          />
        </SettingRow>
        {settings.skipCustom && (
          <>
            <SettingRow
              label="Percentage"
              labelFor="skip-percent"
              help="Skip when it would save less than this percentage. 0 turns this off."
            >
              <NumberInput
                id="skip-percent"
                value={settings.customSkipPercent}
                min={0}
                max={100}
                decimals
                onChange={(customSkipPercent) => update({ customSkipPercent })}
              />
            </SettingRow>
            <SettingRow
              label="Size in MB"
              labelFor="skip-mb"
              help="Skip when it would save less than this many megabytes. 0 turns this off."
            >
              <NumberInput
                id="skip-mb"
                value={settings.customSkipMb}
                min={0}
                max={1_000_000}
                decimals
                onChange={(customSkipMb) => update({ customSkipMb })}
              />
            </SettingRow>
          </>
        )}
        <SettingRow label="Save to" help="Where the new file goes.">
          <Dropdown
            label="Save to"
            value={settings.saveTo}
            options={saveOptions}
            onChange={(saveTo) => update({ saveTo })}
          />
        </SettingRow>
        {settings.saveTo === "custom" && (
          <SettingRow
            label="Path"
            labelFor="pattern"
            help={
              <>
                {"{path}"} is the original’s folder, {"{filename}"} its name
                without the extension and {"{ext}"} its extension. After other
                folders, {"{path}"} nests inside them.
              </>
            }
            stacked
          >
            <TextInput
              id="pattern"
              value={settings.outputPattern}
              fallback={DEFAULT_PATTERN}
              onChange={(outputPattern) => update({ outputPattern })}
            />
          </SettingRow>
        )}
        <SettingRow
          label="Subfolders"
          help="What happens to folders inside a folder you add."
        >
          <Dropdown
            label="Subfolders"
            value={settings.subfolders}
            options={subfolderOptions}
            onChange={(subfolders) => update({ subfolders })}
          />
        </SettingRow>
        <SettingRow
          label="Start automatically"
          help="Starts compressing as soon as videos are added."
          toggle
        >
          <Toggle
            label="Start automatically"
            checked={settings.startAutomatically}
            onChange={(startAutomatically) => update({ startAutomatically })}
          />
        </SettingRow>
        <SettingRow
          label="Keep system awake"
          help="Stops the computer sleeping while videos are compressing."
          toggle
        >
          <Toggle
            label="Keep system awake"
            checked={settings.keepAwake}
            onChange={(keepAwake) => update({ keepAwake })}
          />
        </SettingRow>
        <SettingRow
          label="Notify when done"
          help={
            notificationsBlocked ? (
              <>
                Notifications for Tamp are turned off in System Settings.{" "}
                <a
                  href="x-apple.systempreferences:com.apple.Notifications-Settings.extension"
                  onClick={(e) => {
                    e.preventDefault();
                    api.openNotificationSettings();
                  }}
                >
                  Turn on
                </a>
              </>
            ) : (
              "Sends a notification when every video is finished."
            )
          }
          toggle
        >
          <Toggle
            label="Notify when done"
            checked={settings.notify}
            onChange={(notify) => update({ notify })}
          />
        </SettingRow>
        {/* Flows after the rows: at the bottom when they're short, scrolling
            with them when they're long. */}
        <SettingRow
          label="Check for updates"
          help="Looks for a new version when Tamp opens and once a day."
          toggle
        >
          <Toggle
            label="Check for updates"
            checked={settings.checkUpdates}
            onChange={(checkUpdates) => update({ checkUpdates })}
          />
        </SettingRow>
        <div className="settings-foot">
          <button
            type="button"
            className="btn sec"
            onClick={() => api.resetSettings()}
          >
            Reset to Defaults
          </button>
        </div>
      </div>
    </main>
  );
}
