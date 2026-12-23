import { Link, NavLink, Outlet } from "react-router-dom";
import { ThemeToggle } from "@/theme/ThemeToggle";
import { cn } from "@/lib/utils";

// Pages anyone can open. The private menu never appears here.
// Add an entry when a page is informational and needs no sign-in.
const publicPages: { to: string; label: string; end: boolean }[] = [];

// The public template: a centered page and the theme switch. No account menu.
export function PublicLayout() {
  return (
    <div className="flex min-h-dvh flex-col bg-background text-foreground">
      {publicPages.length > 0 && (
        <header className="flex items-center gap-4 px-6 py-4">
          <Link to="/" className="font-semibold">
            Песочница Dim
          </Link>
          <nav aria-label="Открытые страницы" className="flex gap-1 text-sm">
            {publicPages.map((page) => (
              <NavLink
                key={page.to}
                to={page.to}
                end={page.end}
                className={({ isActive }) =>
                  cn("rounded-md px-3 py-1.5 text-muted-foreground hover:text-foreground", isActive && "bg-muted text-foreground")
                }
              >
                {page.label}
              </NavLink>
            ))}
          </nav>
        </header>
      )}
      <main className="flex flex-1 flex-col items-center justify-center gap-6 px-4 py-10">
        <Outlet />
      </main>
      <footer className="flex justify-center pb-10">
        <ThemeToggle />
      </footer>
    </div>
  );
}
