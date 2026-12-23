import { Monitor, Moon, Sun } from "lucide-react";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";
import { useTheme } from "./ThemeProvider";
import { isThemeMode, type ThemeMode } from "./theme";

// Order of the toggle segments: light, system, dark. Same control as the SSO.
const options: { mode: ThemeMode; label: string; icon: typeof Sun }[] = [
  { mode: "light", label: "Светлая тема", icon: Sun },
  { mode: "system", label: "Системная тема", icon: Monitor },
  { mode: "dark", label: "Тёмная тема", icon: Moon },
];

export function ThemeToggle() {
  const { mode, setMode } = useTheme();

  return (
    <ToggleGroup
      value={[mode]}
      // Base UI sends an empty list when the active item is clicked again; the theme must stay selected.
      onValueChange={(values) => {
        const next = values[0];
        if (isThemeMode(next)) {
          setMode(next);
        }
      }}
      aria-label="Тема оформления"
      spacing={1}
      className="rounded-full border border-border bg-card p-1"
    >
      {options.map((option) => {
        const Icon = option.icon;
        return (
          <Tooltip key={option.mode}>
            <TooltipTrigger
              render={
                <ToggleGroupItem
                  value={option.mode}
                  aria-label={option.label}
                  // TooltipTrigger overwrites data-state, so the active segment is styled by aria-checked.
                  className="size-8 min-w-8 rounded-full px-0 text-muted-foreground aria-checked:bg-muted aria-checked:text-foreground aria-checked:shadow-sm"
                />
              }
            >
              <Icon />
            </TooltipTrigger>
            <TooltipContent side="top" sideOffset={6}>
              {option.label}
            </TooltipContent>
          </Tooltip>
        );
      })}
    </ToggleGroup>
  );
}
