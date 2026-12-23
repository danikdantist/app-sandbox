/**
 * Minimal worker task runtime.
 *
 * Domain callers talk to a typed port and never see Worker, postMessage, request ids, or transfer lists.
 * Fallback to the main thread happens strictly during the worker boot handshake (missing browser APIs,
 * CSP/constructor failure, script load error, or boot timeout). Once the worker is ready, errors thrown
 * inside a task reject that task's promise and never trigger a main-thread fallback.
 */

const DEFAULT_BOOT_TIMEOUT_MS = 1500;

/** Subset of the browser Worker interface used by the runner, so tests can supply an in-memory double. */
export interface WorkerPort {
  postMessage(message: unknown, transfer?: Transferable[]): void;
  addEventListener(type: "message", listener: (event: MessageEvent) => void): void;
  addEventListener(type: "error" | "messageerror", listener: (event: Event) => void): void;
  removeEventListener(type: "message", listener: (event: MessageEvent) => void): void;
  removeEventListener(type: "error" | "messageerror", listener: (event: Event) => void): void;
  terminate(): void;
}

/** Subset of DedicatedWorkerGlobalScope used by exposeTaskHandler. */
export interface DedicatedWorkerScope {
  postMessage(message: unknown, transfer?: Transferable[]): void;
  addEventListener(type: "message", listener: (event: MessageEvent) => void): void;
}

/** Executes requests in either the worker or the main-thread fallback. */
export interface TaskEndpoint<TReq, TRes> {
  handle(request: TReq): TRes | Promise<TRes>;
  dispose?(): void;
}

export interface TaskRunnerOptions<TReq, TRes> {
  /** Instantiates the module worker. Called at most once, during boot. */
  createWorker: () => WorkerPort;
  /** Builds the main-thread endpoint. Called only if the worker fails to boot. */
  createMainEndpoint: () => TaskEndpoint<TReq, TRes>;
  /** Environment capability check evaluated before constructing the worker. */
  canUseWorker?: () => boolean;
  /** Maximum time in ms to wait for the worker's ready signal before falling back to main. */
  bootTimeoutMs?: number;
}

export interface TaskRunner<TReq, TRes> {
  /** Resolves to true when the worker booted cleanly, or false when the main-thread fallback was chosen. */
  runsInWorker(): Promise<boolean>;
  /** Executes one request asynchronously on the chosen target. */
  run(request: TReq, transfer?: Transferable[]): Promise<TRes>;
  /** Terminates the worker or disposes the main-thread endpoint, rejecting any in-flight tasks. */
  dispose(): void;
}

export class TaskRunnerDisposedError extends Error {
  constructor() {
    super("Task runner has been disposed");
    this.name = "TaskRunnerDisposedError";
  }
}

export class WorkerCrashedError extends Error {
  constructor(detail?: string) {
    super(detail ? `Worker crashed: ${detail}` : "Worker crashed");
    this.name = "WorkerCrashedError";
  }
}

type HostToWorkerMessage<TReq> = {
  kind: "run";
  id: number;
  request: TReq;
};

type WorkerToHostMessage<TRes> =
  | { kind: "ready" }
  | { kind: "ok"; id: number; result: TRes }
  | { kind: "err"; id: number; name: string; message: string };

interface Backend<TReq, TRes> {
  readonly inWorker: boolean;
  run(request: TReq, transfer?: Transferable[]): Promise<TRes>;
  dispose(): void;
}

interface PendingTask<TRes> {
  resolve: (value: TRes) => void;
  reject: (error: Error) => void;
}

class WorkerBackend<TReq, TRes> implements Backend<TReq, TRes> {
  readonly inWorker = true;
  private nextId = 1;
  private crashError: Error | null = null;
  private readonly pending = new Map<number, PendingTask<TRes>>();
  private readonly onMessage = (event: MessageEvent) => this.handleMessage(event.data as WorkerToHostMessage<TRes>);
  private readonly onError = (event: Event) => {
    const detail = "message" in event && typeof event.message === "string" ? event.message : undefined;
    this.failAll(new WorkerCrashedError(detail));
  };

  constructor(private readonly worker: WorkerPort) {
    worker.addEventListener("message", this.onMessage);
    worker.addEventListener("error", this.onError);
    worker.addEventListener("messageerror", this.onError);
  }

  run(request: TReq, transfer?: Transferable[]): Promise<TRes> {
    if (this.crashError) return Promise.reject(this.crashError);
    const id = this.nextId++;
    return new Promise<TRes>((resolve, reject) => {
      this.pending.set(id, { resolve, reject });
      const message: HostToWorkerMessage<TReq> = { kind: "run", id, request };
      try {
        if (transfer && transfer.length > 0) {
          this.worker.postMessage(message, transfer);
        } else {
          this.worker.postMessage(message);
        }
      } catch (error) {
        this.pending.delete(id);
        reject(toError(error));
      }
    });
  }

  dispose(): void {
    this.failAll(new TaskRunnerDisposedError());
    this.worker.removeEventListener("message", this.onMessage);
    this.worker.removeEventListener("error", this.onError);
    this.worker.removeEventListener("messageerror", this.onError);
    safeTerminate(this.worker);
  }

  private handleMessage(msg: WorkerToHostMessage<TRes>): void {
    if (!msg || typeof msg !== "object" || msg.kind === "ready") return;
    const entry = this.pending.get(msg.id);
    if (!entry) return;
    this.pending.delete(msg.id);
    if (msg.kind === "ok") {
      entry.resolve(msg.result);
    } else if (msg.kind === "err") {
      const error = new Error(msg.message);
      error.name = msg.name || "Error";
      entry.reject(error);
    }
  }

  private failAll(error: Error): void {
    if (!this.crashError) this.crashError = error;
    for (const entry of this.pending.values()) entry.reject(error);
    this.pending.clear();
  }
}

class MainBackend<TReq, TRes> implements Backend<TReq, TRes> {
  readonly inWorker = false;
  private disposed = false;

  constructor(private readonly endpoint: TaskEndpoint<TReq, TRes>) {}

  async run(request: TReq): Promise<TRes> {
    if (this.disposed) throw new TaskRunnerDisposedError();
    await Promise.resolve();
    if (this.disposed) throw new TaskRunnerDisposedError();
    return this.endpoint.handle(request);
  }

  dispose(): void {
    if (this.disposed) return;
    this.disposed = true;
    this.endpoint.dispose?.();
  }
}

function safeTerminate(worker: WorkerPort | null): void {
  if (!worker) return;
  try {
    worker.terminate();
  } catch {
    // Termination errors on an already failed worker are harmless.
  }
}

function toError(error: unknown): Error {
  return error instanceof Error ? error : new Error(String(error));
}

function bootWorker<TReq, TRes>(createWorker: () => WorkerPort, timeoutMs: number): Promise<WorkerBackend<TReq, TRes>> {
  return new Promise<WorkerBackend<TReq, TRes>>((resolve, reject) => {
    let worker: WorkerPort;
    try {
      worker = createWorker();
    } catch (error) {
      reject(toError(error));
      return;
    }

    let settled = false;
    const cleanup = () => {
      clearTimeout(timer);
      worker.removeEventListener("message", onMessage);
      worker.removeEventListener("error", onError);
      worker.removeEventListener("messageerror", onError);
    };

    const fail = (reason: Error) => {
      if (settled) return;
      settled = true;
      cleanup();
      safeTerminate(worker);
      reject(reason);
    };

    const onMessage = (event: MessageEvent) => {
      const data = event.data as WorkerToHostMessage<TRes> | undefined;
      if (!data || data.kind !== "ready" || settled) return;
      settled = true;
      cleanup();
      resolve(new WorkerBackend<TReq, TRes>(worker));
    };

    const onError = () => fail(new Error("Worker failed during startup"));
    const timer = setTimeout(() => fail(new Error(`Worker startup timed out after ${timeoutMs}ms`)), timeoutMs);

    worker.addEventListener("message", onMessage);
    worker.addEventListener("error", onError);
    worker.addEventListener("messageerror", onError);
  });
}

/**
 * Creates an isolated task runner that probes the worker once on startup and falls back to the main thread
 * only if the worker cannot be started.
 */
export function createTaskRunner<TReq, TRes>(options: TaskRunnerOptions<TReq, TRes>): TaskRunner<TReq, TRes> {
  const canUseWorker = options.canUseWorker ?? (() => typeof Worker !== "undefined");
  const bootTimeoutMs = options.bootTimeoutMs ?? DEFAULT_BOOT_TIMEOUT_MS;

  let disposed = false;
  let resolvedBackend: Backend<TReq, TRes> | null = null;
  let backendPromise: Promise<Backend<TReq, TRes>> | null = null;

  const ensureBackend = (): Promise<Backend<TReq, TRes>> => {
    if (disposed) return Promise.reject(new TaskRunnerDisposedError());
    if (backendPromise) return backendPromise;

    backendPromise = (async () => {
      let chosen: Backend<TReq, TRes>;
      if (!canUseWorker()) {
        chosen = new MainBackend(options.createMainEndpoint());
      } else {
        try {
          chosen = await bootWorker<TReq, TRes>(options.createWorker, bootTimeoutMs);
        } catch {
          if (disposed) throw new TaskRunnerDisposedError();
          chosen = new MainBackend(options.createMainEndpoint());
        }
      }
      if (disposed) {
        chosen.dispose();
        throw new TaskRunnerDisposedError();
      }
      resolvedBackend = chosen;
      return chosen;
    })();

    return backendPromise;
  };

  return {
    async runsInWorker(): Promise<boolean> {
      const backend = await ensureBackend();
      return backend.inWorker;
    },
    async run(request: TReq, transfer?: Transferable[]): Promise<TRes> {
      const backend = await ensureBackend();
      return backend.run(request, transfer);
    },
    dispose(): void {
      if (disposed) return;
      disposed = true;
      resolvedBackend?.dispose();
    },
  };
}

export interface ExposeTaskOptions<TRes> {
  /** Lists transferables in a task result so buffers move back zero-copy. */
  transferResult?: (result: TRes) => Transferable[];
  /** Override for tests; defaults to the dedicated worker global scope (`self`). */
  scope?: DedicatedWorkerScope;
}

/**
 * Wires a TaskEndpoint inside a dedicated Web Worker script and immediately signals readiness to the host.
 */
export function exposeTaskHandler<TReq, TRes>(
  endpoint: TaskEndpoint<TReq, TRes>,
  options: ExposeTaskOptions<TRes> = {},
): void {
  const scope = options.scope ?? (self as unknown as DedicatedWorkerScope);

  scope.addEventListener("message", (event: MessageEvent) => {
    const data = event.data as HostToWorkerMessage<TReq> | undefined;
    if (!data || data.kind !== "run") return;

    void Promise.resolve()
      .then(() => endpoint.handle(data.request))
      .then(
        (result) => {
          const reply: WorkerToHostMessage<TRes> = { kind: "ok", id: data.id, result };
          const transfer = options.transferResult?.(result);
          if (transfer && transfer.length > 0) {
            scope.postMessage(reply, transfer);
          } else {
            scope.postMessage(reply);
          }
        },
        (error: unknown) => {
          const err = toError(error);
          const reply: WorkerToHostMessage<TRes> = {
            kind: "err",
            id: data.id,
            name: err.name,
            message: err.message,
          };
          scope.postMessage(reply);
        },
      );
  });

  const ready: WorkerToHostMessage<TRes> = { kind: "ready" };
  scope.postMessage(ready);
}
