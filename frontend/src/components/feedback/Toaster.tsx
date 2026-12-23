import { X } from "lucide-react";
import { createContext, useCallback, useContext, useMemo, useSyncExternalStore, type ReactNode } from "react";
import { useNavigate } from "react-router-dom";
import { Button } from "@/components/ui/button";
import { ToastStore, type ShowToastOptions } from "./ToastStore";

const ToastContext = createContext<ToastStore | null>(null);

/** Owns the toasts of the page. Put it above everything that shows or lists toasts. */
export function ToastProvider({ children }: { children: ReactNode }) {
  const store = useMemo(() => new ToastStore(), []);
  return <ToastContext.Provider value={store}>{children}</ToastContext.Provider>;
}

function useToastStore(): ToastStore {
  const store = useContext(ToastContext);
  if (!store) {
    throw new Error("toasts must be used inside ToastProvider");
  }
  return store;
}

/** Returns the function that shows a toast with the given text (and optional click target). */
export function useShowToast(): (text: string, options?: ShowToastOptions) => void {
  const store = useToastStore();
  return useCallback((text, options) => store.show(text, options), [store]);
}

/** The toasts in the bottom right corner. */
export function Toaster() {
  const store = useToastStore();
  const navigate = useNavigate();
  const toasts = useSyncExternalStore(store.subscribe, store.snapshot);
  return (
    <div
      className="pointer-events-none fixed right-4 bottom-4 z-50 flex w-80 max-w-[calc(100vw-2rem)] flex-col gap-2"
      role="region"
      aria-label="Уведомления"
    >
      {toasts.map((toast) => (
        <div
          key={toast.id}
          role="status"
          className="pointer-events-auto flex items-start gap-2 rounded-lg border bg-card p-3 text-sm text-card-foreground shadow-md"
        >
          {toast.href ? (
            <button
              type="button"
              className="flex-1 text-left hover:underline"
              onClick={() => {
                store.dismiss(toast.id);
                navigate(toast.href!);
              }}
            >
              {toast.text}
            </button>
          ) : (
            <span className="flex-1">{toast.text}</span>
          )}
          <Button variant="ghost" size="icon-xs" aria-label="Закрыть уведомление" onClick={() => store.dismiss(toast.id)}>
            <X />
          </Button>
        </div>
      ))}
    </div>
  );
}
