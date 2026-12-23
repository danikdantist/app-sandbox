import { Button } from "@/components/ui/button";
import { cn } from "@/lib/utils";

export type SidebarItem = {
  id: string;
  label: string;
  kind: "room" | "dm";
};

/** Rooms and DMs list with create / open actions. */
export function ConversationSidebar({
  rooms,
  dms,
  selectedId,
  onSelect,
  onCreateRoom,
  onOpenDm,
}: {
  rooms: SidebarItem[];
  dms: SidebarItem[];
  selectedId: string | null;
  onSelect: (id: string) => void;
  onCreateRoom: () => void;
  onOpenDm: () => void;
}) {
  return (
    <aside className="flex w-56 shrink-0 flex-col gap-4 border-r border-border pr-3">
      <section className="flex flex-col gap-2">
        <div className="flex items-center justify-between gap-2">
          <h2 className="text-xs font-semibold tracking-wide text-muted-foreground uppercase">Комнаты</h2>
          <Button type="button" variant="ghost" size="xs" onClick={onCreateRoom}>
            +
          </Button>
        </div>
        <ItemList items={rooms} selectedId={selectedId} onSelect={onSelect} empty="Пока нет комнат" />
      </section>
      <section className="flex flex-col gap-2">
        <div className="flex items-center justify-between gap-2">
          <h2 className="text-xs font-semibold tracking-wide text-muted-foreground uppercase">Личные</h2>
          <Button type="button" variant="ghost" size="xs" onClick={onOpenDm}>
            +
          </Button>
        </div>
        <ItemList items={dms} selectedId={selectedId} onSelect={onSelect} empty="Нет диалогов" />
      </section>
    </aside>
  );
}

function ItemList({
  items,
  selectedId,
  onSelect,
  empty,
}: {
  items: SidebarItem[];
  selectedId: string | null;
  onSelect: (id: string) => void;
  empty: string;
}) {
  if (items.length === 0) {
    return <p className="text-xs text-muted-foreground">{empty}</p>;
  }
  return (
    <ul className="flex flex-col gap-0.5">
      {items.map((item) => (
        <li key={item.id}>
          <button
            type="button"
            onClick={() => onSelect(item.id)}
            className={cn(
              "w-full rounded-md px-2 py-1.5 text-left text-sm hover:bg-muted",
              selectedId === item.id && "bg-muted font-medium",
            )}
          >
            {item.label}
          </button>
        </li>
      ))}
    </ul>
  );
}
