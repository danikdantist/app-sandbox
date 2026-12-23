import { ArrowLeftRight, ChevronDown, DoorOpen, LogOut, Settings } from "lucide-react";
import { useAuth } from "@/auth/AuthProvider";
import { SSO_ACCOUNT_URL } from "@/auth/oidc";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuGroup,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";

// The signed-in user: the account settings in the SSO and three ways to leave.
export function UserMenu() {
  const { user, switchUser, leaveApp, signOutEverywhere } = useAuth();
  if (!user) {
    return null;
  }
  const name = typeof user.profile.name === "string" ? user.profile.name : undefined;
  const email = typeof user.profile.email === "string" ? user.profile.email : undefined;
  const title = name || email || "Аккаунт";

  return (
    <DropdownMenu>
      <DropdownMenuTrigger render={<Button variant="ghost" className="h-auto gap-2 py-1.5 pr-2 pl-1.5" aria-label="Меню аккаунта" />}>
        <span className="flex size-7 items-center justify-center rounded-full bg-muted text-xs font-semibold uppercase">{title.slice(0, 1)}</span>
        <span className="hidden max-w-48 truncate text-sm sm:inline">{title}</span>
        <ChevronDown className="text-muted-foreground" />
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" className="w-64">
        {/* GroupLabel must live inside a group: Base UI throws otherwise and the page unmounts. */}
        <DropdownMenuGroup>
          <DropdownMenuLabel className="flex flex-col gap-0.5">
            {name && <span className="truncate text-sm font-medium text-foreground">{name}</span>}
            {email && <span className="truncate text-xs font-normal text-muted-foreground">{email}</span>}
          </DropdownMenuLabel>
        </DropdownMenuGroup>
        <DropdownMenuSeparator />
        <DropdownMenuGroup>
          <DropdownMenuItem render={<a href={SSO_ACCOUNT_URL} />}>
            <Settings />
            Настройки аккаунта
          </DropdownMenuItem>
          <DropdownMenuItem onClick={() => void switchUser()}>
            <ArrowLeftRight />
            Сменить пользователя
          </DropdownMenuItem>
        </DropdownMenuGroup>
        <DropdownMenuSeparator />
        <DropdownMenuGroup>
          <DropdownMenuItem onClick={() => void leaveApp()}>
            <DoorOpen />
            Выйти из приложения
          </DropdownMenuItem>
          <DropdownMenuItem variant="destructive" onClick={() => void signOutEverywhere()}>
            <LogOut />
            Выйти совсем
          </DropdownMenuItem>
        </DropdownMenuGroup>
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
