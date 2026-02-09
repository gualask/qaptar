import type { AppSelector, ProcessInfo } from "@/types";

export function selectorKeyFromSelector(sel: AppSelector | null): string | null {
  if (!sel) return null;
  if (sel.type === "ByExePath") return `exe:${sel.exe_path}`;
  return `name:${sel.name}`;
}

export function selectorKeyFromProcess(process: ProcessInfo): string {
  if (process.exe_path) return `exe:${process.exe_path}`;
  return `name:${process.name}`;
}
