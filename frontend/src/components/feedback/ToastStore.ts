export interface ToastItem {
  id: number;
  text: string;
  /** When set, clicking the toast navigates here (SPA path + search). */
  href?: string;
}

export type ShowToastOptions = {
  href?: string;
};

/** The toasts on the screen. The list is replaced on every change, so React can compare snapshots. */
export class ToastStore {
  private items: readonly ToastItem[] = [];
  private nextId = 1;
  private readonly listeners = new Set<() => void>();
  private readonly timers = new Map<number, ReturnType<typeof setTimeout>>();

  constructor(private readonly lifetimeMs = 6000) {}

  /** The toasts now on the screen, oldest first. */
  snapshot = (): readonly ToastItem[] => this.items;

  subscribe = (listener: () => void): (() => void) => {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  };

  /** Shows the text and removes it by itself after the lifetime. */
  show(text: string, options?: ShowToastOptions): void {
    const id = this.nextId++;
    this.items = [...this.items, { id, text, href: options?.href }];
    this.timers.set(id, setTimeout(() => this.dismiss(id), this.lifetimeMs));
    this.notify();
  }

  dismiss(id: number): void {
    clearTimeout(this.timers.get(id));
    this.timers.delete(id);
    const rest = this.items.filter((item) => item.id !== id);
    if (rest.length !== this.items.length) {
      this.items = rest;
      this.notify();
    }
  }

  private notify(): void {
    for (const listener of this.listeners) {
      listener();
    }
  }
}
