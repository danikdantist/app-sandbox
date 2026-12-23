/** Compact list of who is online in the conversation. */
export function PresenceList({ members }: { members: { id: string; label: string }[] }) {
  if (members.length === 0) {
    return <p className="text-xs text-muted-foreground">Никого онлайн</p>;
  }
  return (
    <ul className="flex flex-wrap gap-1.5" aria-label="Кто онлайн">
      {members.map((m) => (
        <li key={m.id} className="rounded-full bg-muted px-2 py-0.5 text-xs text-foreground">
          <span className="mr-1 inline-block size-1.5 rounded-full bg-emerald-500" aria-hidden />
          {m.label}
        </li>
      ))}
    </ul>
  );
}
