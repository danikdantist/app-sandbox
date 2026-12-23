import { RuntimeConfig } from "./runtimeConfig";

// Read once at start: the module waits for /config.json, so every importer sees a ready value.
export const runtimeConfig = await RuntimeConfig.load();
