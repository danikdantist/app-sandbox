import { useTransport } from "@connectrpc/connect-query";
import { createClient } from "@connectrpc/connect";
import { useQueries, type QueryClient } from "@tanstack/react-query";
import { useMemo } from "react";
import { Chat } from "@/gen/sandbox/chat/v1/chat_pb";

/** The server accepts at most this many user ids per GetProfiles call. */
export const MAX_PROFILES_PER_CALL = 100;

/** The one call the batcher needs. The Connect client satisfies it structurally, and tests pass a fake. */
export interface ProfileSource {
  getProfiles(request: { userIds: string[] }): Promise<{ profiles: { userId: string; nickname: string }[] }>;
}

export interface ProfileBatcher {
  /** Resolves with the nickname of userId, or "" when the user has none. */
  load(userId: string): Promise<string>;
}

type Waiter = { resolve: (nickname: string) => void; reject: (error: unknown) => void };

/**
 * Joins the nickname requests of one tick into GetProfiles calls. Each user id is asked once per call even if
 * several callers ask for it. TanStack Query owns the cache, retries and loading states around this.
 */
export function createProfileBatcher(source: ProfileSource): ProfileBatcher {
  let waiting = new Map<string, Waiter[]>();
  let scheduled = false;

  const send = async (userIds: string[], waiters: Map<string, Waiter[]>) => {
    try {
      const response = await source.getProfiles({ userIds });
      const nicknames = new Map(response.profiles.map((p) => [p.userId, p.nickname]));
      for (const userId of userIds) {
        for (const waiter of waiters.get(userId) ?? []) {
          waiter.resolve(nicknames.get(userId) ?? "");
        }
      }
    } catch (error) {
      for (const userId of userIds) {
        for (const waiter of waiters.get(userId) ?? []) {
          waiter.reject(error);
        }
      }
    }
  };

  const flush = () => {
    scheduled = false;
    const batch = waiting;
    waiting = new Map();
    const ids = [...batch.keys()];
    for (let i = 0; i < ids.length; i += MAX_PROFILES_PER_CALL) {
      void send(ids.slice(i, i + MAX_PROFILES_PER_CALL), batch);
    }
  };

  return {
    load(userId) {
      return new Promise<string>((resolve, reject) => {
        const list = waiting.get(userId) ?? [];
        list.push({ resolve, reject });
        waiting.set(userId, list);
        if (!scheduled) {
          scheduled = true;
          // A macrotask lets the queries mounted in the same commit join one call.
          setTimeout(flush, 0);
        }
      });
    },
  };
}

/** What the UI shows for a user: the nickname if there is one, otherwise a short id. */
export function nicknameLabel(userId: string, nickname: string): string {
  return nickname || userId.slice(0, 8);
}

export const nicknameKey = (userId: string) => ["chat-nickname", userId] as const;

/** Query options shared by the hooks and the history preload, so they hit the same cache entry. */
export function nicknameQuery(batcher: ProfileBatcher, userId: string) {
  return {
    queryKey: nicknameKey(userId),
    queryFn: () => batcher.load(userId),
    staleTime: Infinity,
  };
}

/** The batcher bound to the connect-query transport; one per transport. */
export function useProfileBatcher(): ProfileBatcher {
  const transport = useTransport();
  return useMemo(() => createProfileBatcher(createClient(Chat, transport)), [transport]);
}

/**
 * Loads the nicknames of userIds that are not cached yet and returns a label function. Labels show a short id
 * until the nickname arrives; the component re-renders by itself when it does.
 */
export function useNicknames(userIds: readonly string[]): (userId: string) => string {
  const batcher = useProfileBatcher();
  const unique = [...new Set(userIds.filter((id) => id !== ""))];
  const results = useQueries({ queries: unique.map((id) => nicknameQuery(batcher, id)) });
  const nicknames = new Map<string, string>();
  unique.forEach((id, i) => nicknames.set(id, results[i]?.data ?? ""));
  return (userId) => nicknameLabel(userId, nicknames.get(userId) ?? "");
}

/**
 * Waits for the nicknames of a history page before it is shown, so the first paint has names instead of ids.
 * A failed lookup does not block the page: those authors show short ids.
 */
export async function ensureNicknames(queryClient: QueryClient, batcher: ProfileBatcher, userIds: readonly string[]) {
  const unique = [...new Set(userIds.filter((id) => id !== ""))];
  await Promise.allSettled(unique.map((id) => queryClient.ensureQueryData(nicknameQuery(batcher, id))));
}
