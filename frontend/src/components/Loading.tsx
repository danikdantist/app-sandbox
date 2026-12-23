import { cn } from "@/lib/utils";

// The loading state of the app. The styles (dim-loader, dim-spinner, dim-fade-in) are defined in index.html,
// next to the first paint, so the screen keeps its look from the moment the page opens.
// fullPage: the whole screen. deferred: the line fades in after a short wait, so quick loads do not flash.
export function Loading({ label, fullPage = false, deferred = false }: { label: string; fullPage?: boolean; deferred?: boolean }) {
  return (
    <div
      role="status"
      className={cn(
        fullPage ? "dim-loader" : "flex items-center gap-3 text-sm text-muted-foreground",
        deferred && "dim-fade-in",
      )}
    >
      <span className="dim-spinner" aria-hidden="true" />
      <span>{label}</span>
    </div>
  );
}
