import type { FallbackReason } from "@dim/fast";
import type { SessionStatus } from "./session";

const FALLBACK_TEXT: Record<FallbackReason, string> = {
  timeout: "WebTransport не ответил вовремя",
  error: "WebTransport не удалось открыть",
  unsupported: "браузер не поддерживает WebTransport",
  "blocked-for-test": "WebTransport запрещён кнопкой",
  "server-disabled": "сервер не предлагает WebTransport",
};

export function fallbackText(reason: FallbackReason): string {
  return FALLBACK_TEXT[reason];
}

/** One line for the state of the connection. */
export function describeStatus(status: SessionStatus): string {
  switch (status.phase) {
    case "idle":
      return "не подключено";
    case "connecting":
      return status.attempt > 1 ? `подключаемся, попытка ${status.attempt}…` : "подключаемся…";
    case "ready":
      return "подключено";
    case "waiting":
      return `нет связи (${status.reason}), повтор через ${Math.round(status.retryInMs / 1000)} с`;
    case "failed":
      return `вход отклонён: ${status.message}`;
  }
}
