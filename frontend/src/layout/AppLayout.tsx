import { Link, NavLink, Outlet } from "react-router-dom";
import { ConnectionBadge } from "@/components/feedback/ConnectionBadge";
import { Toaster } from "@/components/feedback/Toaster";
import { ChatDmListener } from "@/features/chat/ChatDmListener";
import { NotifyListener } from "@/features/notify";
import { Separator } from "@/components/ui/separator";
import { ThemeToggle } from "@/theme/ThemeToggle";
import { cn } from "@/lib/utils";
import { UserMenu } from "./UserMenu";

// Pages behind the sign-in. The public welcome page has its own template.
const menu = [
  { to: "/go", label: "Go", end: true },
  { to: "/rust", label: "Rust", end: true },
  { to: "/ws-common", label: "ws-common", end: true },
  { to: "/chat", label: "Чат", end: true },
  { to: "/draw", label: "Рисовалка", end: true },
];

// Template for signed-in pages: header with the menu, the theme and the user.
export function AppLayout() {
  return (
    <div className="flex min-h-dvh flex-col bg-background text-foreground">
      <header className="flex flex-wrap items-center gap-4 px-6 py-4">
        <Link to="/" className="font-semibold">
          Песочница Dim
        </Link>
        <nav aria-label="Меню песочницы" className="flex gap-1 text-sm">
          {menu.map((item) => (
            <NavLink
              key={item.to}
              to={item.to}
              end={item.end}
              className={({ isActive }) =>
                cn("rounded-md px-3 py-1.5 text-muted-foreground hover:text-foreground", isActive && "bg-muted text-foreground")
              }
            >
              {item.label}
            </NavLink>
          ))}
        </nav>
        <div className="ml-auto flex items-center gap-3 text-sm">
          <ConnectionBadge />
          <ThemeToggle />
          <UserMenu />
        </div>
      </header>
      <Separator />
      <main className="mx-auto w-full max-w-5xl flex-1 px-6 py-10">
        <Outlet />
      </main>
      <NotifyListener />
      <ChatDmListener />
      <Toaster />
    </div>
  );
}
