import type { AppSelector } from "@/types";
import type { AppEntry } from "@/features/appSelection/appEntries";
import { basename } from "@/features/appSelection/appEntries";

export function isValidSelector(sel: AppSelector | null): boolean {
  if (!sel) return false;
  if (sel.type === "ByExePath") return sel.exe_path.trim().length > 0;
  return sel.name.trim().length > 0;
}

export function selectorLabel(sel: AppSelector | null): string {
  if (!sel) return "None";
  if (sel.type === "ByExePath") return sel.exe_path;
  return sel.name;
}

export function selectorDisplay(sel: AppSelector): string {
  if (sel.type === "ByExePath") return basename(sel.exe_path);
  return sel.name;
}

export function selectorFromAppEntry(entry: AppEntry): AppSelector {
  if (entry.exe_path) {
    return { type: "ByExePath", exe_path: entry.exe_path };
  }
  return { type: "ByName", name: entry.name };
}
