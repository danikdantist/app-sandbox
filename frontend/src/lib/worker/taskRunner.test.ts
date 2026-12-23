import { afterEach, describe, expect, it, vi } from "vitest";
import {
  createTaskRunner,
  exposeTaskHandler,
  TaskRunnerDisposedError,
  WorkerCrashedError,
  type DedicatedWorkerScope,
  type TaskEndpoint,
  type WorkerPort,
} from "./taskRunner";

/** In-memory bridge between WorkerPort (host) and DedicatedWorkerScope (worker) for deterministic unit tests. */
function makeFakeWorkerChannel() {
  const hostMessageListeners = new Set<(event: MessageEvent) => void>();
  const hostErrorListeners = new Set<(event: Event) => void>();
  const workerMessageListeners = new Set<(event: MessageEvent) => void>();
  const hostTransfers: Transferable[][] = [];
  const workerTransfers: Transferable[][] = [];
  let terminated = false;

  const port: WorkerPort = {
    postMessage(message, transfer) {
      if (terminated) return;
      if (transfer) hostTransfers.push(transfer);
      queueMicrotask(() => {
        if (terminated) return;
        for (const listener of [...workerMessageListeners]) {
          listener({ data: message } as MessageEvent);
        }
      });
    },
    addEventListener(type: "message" | "error" | "messageerror", listener: ((event: MessageEvent) => void) | ((event: Event) => void)) {
      if (type === "message") hostMessageListeners.add(listener as (event: MessageEvent) => void);
      else hostErrorListeners.add(listener as (event: Event) => void);
    },
    removeEventListener(type: "message" | "error" | "messageerror", listener: ((event: MessageEvent) => void) | ((event: Event) => void)) {
      if (type === "message") hostMessageListeners.delete(listener as (event: MessageEvent) => void);
      else hostErrorListeners.delete(listener as (event: Event) => void);
    },
    terminate() {
      terminated = true;
    },
  };

  const scope: DedicatedWorkerScope = {
    postMessage(message, transfer) {
      if (terminated) return;
      if (transfer) workerTransfers.push(transfer);
      queueMicrotask(() => {
        if (terminated) return;
        for (const listener of [...hostMessageListeners]) {
          listener({ data: message } as MessageEvent);
        }
      });
    },
    addEventListener(_type, listener) {
      workerMessageListeners.add(listener);
    },
  };

  const emitError = (detail = "script load failed") => {
    for (const listener of [...hostErrorListeners]) {
      listener(Object.assign(new Event("error"), { message: detail }));
    }
  };

  return {
    port,
    scope,
    emitError,
    hostTransfers,
    workerTransfers,
    isTerminated: () => terminated,
  };
}

afterEach(() => {
  vi.useRealTimers();
});

describe("createTaskRunner", () => {
  it("runs tasks in the worker when boot succeeds and forwards transferables both ways", async () => {
    const channel = makeFakeWorkerChannel();
    const createMainEndpoint = vi.fn<() => TaskEndpoint<Uint8Array, Uint8Array>>();

    const runner = createTaskRunner<Uint8Array, Uint8Array>({
      canUseWorker: () => true,
      createWorker: () => {
        exposeTaskHandler<Uint8Array, Uint8Array>(
          {
            handle(input) {
              const out = new Uint8Array(input.length);
              for (let i = 0; i < input.length; i++) out[i] = input[i] + 1;
              return out;
            },
          },
          { scope: channel.scope, transferResult: (res) => [res.buffer] },
        );
        return channel.port;
      },
      createMainEndpoint,
    });

    await expect(runner.runsInWorker()).resolves.toBe(true);
    expect(createMainEndpoint).not.toHaveBeenCalled();

    const payload = new Uint8Array([1, 2, 3]);
    const result = await runner.run(payload, [payload.buffer]);
    expect([...result]).toEqual([2, 3, 4]);
    expect(channel.hostTransfers).toHaveLength(1);
    expect(channel.workerTransfers).toHaveLength(1);

    runner.dispose();
    expect(channel.isTerminated()).toBe(true);
  });

  it("falls back to main when canUseWorker returns false without instantiating the worker", async () => {
    const createWorker = vi.fn();
    const runner = createTaskRunner<number, number>({
      canUseWorker: () => false,
      createWorker,
      createMainEndpoint: () => ({ handle: (x) => x * 2 }),
    });

    await expect(runner.runsInWorker()).resolves.toBe(false);
    await expect(runner.run(21)).resolves.toBe(42);
    expect(createWorker).not.toHaveBeenCalled();
  });

  it("falls back to main when the worker constructor throws (e.g. CSP block)", async () => {
    const runner = createTaskRunner<string, string>({
      canUseWorker: () => true,
      createWorker: () => {
        throw new Error("SecurityError: blocked by CSP");
      },
      createMainEndpoint: () => ({ handle: (s) => `main:${s}` }),
    });

    await expect(runner.runsInWorker()).resolves.toBe(false);
    await expect(runner.run("ping")).resolves.toBe("main:ping");
  });

  it("falls back to main and terminates the worker when an error fires during boot", async () => {
    const channel = makeFakeWorkerChannel();
    const runner = createTaskRunner<number, number>({
      canUseWorker: () => true,
      createWorker: () => {
        queueMicrotask(() => channel.emitError("404 worker.js"));
        return channel.port;
      },
      createMainEndpoint: () => ({ handle: (n) => n + 10 }),
    });

    await expect(runner.runsInWorker()).resolves.toBe(false);
    expect(channel.isTerminated()).toBe(true);
    await expect(runner.run(5)).resolves.toBe(15);
  });

  it("falls back to main when the worker never sends ready within bootTimeoutMs", async () => {
    vi.useFakeTimers();
    const channel = makeFakeWorkerChannel();
    const runner = createTaskRunner<number, number>({
      canUseWorker: () => true,
      bootTimeoutMs: 200,
      createWorker: () => channel.port, // never calls exposeTaskHandler
      createMainEndpoint: () => ({ handle: (n) => n * 3 }),
    });

    const check = runner.runsInWorker();
    await vi.advanceTimersByTimeAsync(200);
    await expect(check).resolves.toBe(false);
    expect(channel.isTerminated()).toBe(true);
    await expect(runner.run(7)).resolves.toBe(21);
  });

  it("NEVER falls back to main when a task throws inside a healthy worker", async () => {
    const channel = makeFakeWorkerChannel();
    const createMainEndpoint = vi.fn(() => ({ handle: () => "from-main" }));

    class DomainValidationError extends Error {
      constructor(message: string) {
        super(message);
        this.name = "DomainValidationError";
      }
    }

    const runner = createTaskRunner<string, string>({
      canUseWorker: () => true,
      createWorker: () => {
        exposeTaskHandler<string, string>(
          {
            handle(input) {
              if (input === "bad") throw new DomainValidationError("invalid stroke payload");
              return `worker:${input}`;
            },
          },
          { scope: channel.scope },
        );
        return channel.port;
      },
      createMainEndpoint,
    });

    await expect(runner.run("bad")).rejects.toMatchObject({
      name: "DomainValidationError",
      message: "invalid stroke payload",
    });
    expect(createMainEndpoint).not.toHaveBeenCalled();
    expect(channel.isTerminated()).toBe(false);

    // Subsequent valid tasks still execute in the same worker.
    await expect(runner.run("good")).resolves.toBe("worker:good");
    expect(createMainEndpoint).not.toHaveBeenCalled();
  });

  it("rejects in-flight tasks with WorkerCrashedError if the worker crashes after boot without falling back to main", async () => {
    const channel = makeFakeWorkerChannel();
    const createMainEndpoint = vi.fn(() => ({ handle: () => 1 }));

    const runner = createTaskRunner<number, number>({
      canUseWorker: () => true,
      createWorker: () => {
        exposeTaskHandler<number, number>(
          {
            handle: () => new Promise<number>(() => {}), // stays pending
          },
          { scope: channel.scope },
        );
        return channel.port;
      },
      createMainEndpoint,
    });

    await expect(runner.runsInWorker()).resolves.toBe(true);
    const pending = runner.run(1);
    channel.emitError("out of memory");
    await expect(pending).rejects.toBeInstanceOf(WorkerCrashedError);
    expect(createMainEndpoint).not.toHaveBeenCalled();
  });

  it("disposes cleanly on main fallback and rejects subsequent calls", async () => {
    const disposeMain = vi.fn();
    const runner = createTaskRunner<number, number>({
      canUseWorker: () => false,
      createWorker: () => {
        throw new Error("unused");
      },
      createMainEndpoint: () => ({ handle: (n) => n, dispose: disposeMain }),
    });

    await expect(runner.run(1)).resolves.toBe(1);
    runner.dispose();
    expect(disposeMain).toHaveBeenCalledOnce();
    await expect(runner.run(2)).rejects.toBeInstanceOf(TaskRunnerDisposedError);
  });
});
