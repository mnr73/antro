/** Settings of this window that live in files (see the antro-settings skill). Never the core's. */
import { invoke } from "@tauri-apps/api/core";

export interface LocalConfig {
    preferences: Record<string, unknown> | null;
    /** Sound kind to the file that replaces it. */
    sounds: Record<string, string>;
    skillsDir: string;
}

export const local = {
    config: () => invoke<LocalConfig>("local_config"),
    setPreferences: (preferences: object) => invoke<void>("set_preferences", { preferences }),
    readSound: (kind: string) => invoke<ArrayBuffer>("read_sound", { kind }),
    setSound: (kind: string, format: string, data: Uint8Array) =>
        invoke<void>("set_sound", { kind, format, data: Array.from(data) }),
    removeSound: (kind: string) => invoke<void>("remove_sound", { kind }),
};
