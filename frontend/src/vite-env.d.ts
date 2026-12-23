/// <reference types="vite/client" />

interface ImportMetaEnv {
  // "true" → application/proto; "false" → application/json. Set in .env.* or the build command.
  readonly VITE_CONNECT_BINARY?: string;
}

interface ImportMeta {
  readonly env: ImportMetaEnv;
}
