import { useMutation } from "@connectrpc/connect-query";
import { useState, type FormEvent } from "react";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Chat } from "@/gen/sandbox/chat/v1/chat_pb";

const MAX_NICKNAME_LENGTH = 32;

/**
 * Asks the user for a chat nickname before the chat opens. The suggestion comes from the SSO name,
 * but the server stores only the nickname the user confirms here.
 */
export function NicknameSetup({ suggested, onSaved }: { suggested: string; onSaved: () => void }) {
  const [value, setValue] = useState(suggested);
  const [error, setError] = useState<string | null>(null);
  const { mutateAsync: setNicknameAsync, isPending } = useMutation(Chat.method.setNickname);

  const submit = async (event: FormEvent) => {
    event.preventDefault();
    setError(null);
    try {
      await setNicknameAsync({ nickname: value.trim() });
      onSaved();
    } catch (err) {
      setError(err instanceof Error ? err.message : "Не удалось сохранить ник");
    }
  };

  return (
    <section className="mx-auto flex max-w-md flex-col gap-4 py-8">
      <div>
        <h1 className="text-lg font-semibold">Выберите ник для чата</h1>
        <p className="text-sm text-muted-foreground">
          Так вас будут видеть в комнатах и личных сообщениях. Ник можно поменять позже, имя из SSO не меняется.
        </p>
      </div>
      <form className="flex flex-col gap-3" onSubmit={(e) => void submit(e)}>
        <Input
          value={value}
          maxLength={MAX_NICKNAME_LENGTH}
          disabled={isPending}
          placeholder="Например, Alice"
          aria-label="Ник в чате"
          onChange={(e) => setValue(e.target.value)}
        />
        <Button type="submit" disabled={isPending || !value.trim()}>
          Сохранить ник
        </Button>
      </form>
      {error && (
        <Alert variant="destructive">
          <AlertTitle>Ник не сохранён</AlertTitle>
          <AlertDescription>{error}</AlertDescription>
        </Alert>
      )}
    </section>
  );
}
