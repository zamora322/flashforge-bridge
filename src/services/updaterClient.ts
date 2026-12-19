import { check, type Update } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";
import { openUrl } from "@tauri-apps/plugin-opener";

export const GITHUB_REPO_URL = "https://github.com/zamora322/flashforge-bridge";
export const GITHUB_ISSUES_URL =
  "https://github.com/zamora322/flashforge-bridge/issues";
export const RELEASES_LATEST_URL =
  "https://github.com/zamora322/flashforge-bridge/releases/latest";

export interface UpdateProgressInfo {
  phase: "downloading" | "installing";
  downloadedBytes: number;
  totalBytes?: number;
  progressPercent?: number;
}

export async function checkForUpdate(): Promise<Update | null> {
  return check();
}

export async function installUpdate(
  update: Update,
  onProgress: (info: UpdateProgressInfo) => void
): Promise<void> {
  let downloadedBytes = 0;
  let totalBytes: number | undefined;

  await update.downloadAndInstall((event) => {
    switch (event.event) {
      case "Started":
        totalBytes = event.data.contentLength;
        onProgress({
          phase: "downloading",
          downloadedBytes: 0,
          totalBytes,
          progressPercent: totalBytes ? 0 : undefined,
        });
        break;
      case "Progress":
        downloadedBytes += event.data.chunkLength;
        onProgress({
          phase: "downloading",
          downloadedBytes,
          totalBytes,
          progressPercent:
            totalBytes && totalBytes > 0
              ? Math.min(100, Math.round((downloadedBytes / totalBytes) * 100))
              : undefined,
        });
        break;
      case "Finished":
        onProgress({
          phase: "installing",
          downloadedBytes,
          totalBytes,
          progressPercent: 100,
        });
        break;
    }
  });

  await relaunch();
}

export async function openExternalUrl(url: string): Promise<void> {
  await openUrl(url);
}

export async function openReleasesPage(): Promise<void> {
  await openUrl(RELEASES_LATEST_URL);
}
