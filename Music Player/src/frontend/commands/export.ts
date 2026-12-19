import { invoke } from '@tauri-apps/api/core';

export interface ExportResult {
  copied: number;
  skipped: number;
  folder: string;
  jsonPath: string;
}

export async function pickExportFolder(): Promise<string | null> {
  try {
    const { open } = await import('@tauri-apps/plugin-dialog');
    const r = await open({ directory: true, multiple: false, title: 'Choose export folder' });
    return typeof r === 'string' ? r : null;
  } catch {
    return null;
  }
}

export function exportToFolder(folder: string, jsonName: string, jsonContent: string, sources: string[]) {
  return invoke<ExportResult>('export_to_folder', { folder, jsonName, jsonContent, sources });
}
