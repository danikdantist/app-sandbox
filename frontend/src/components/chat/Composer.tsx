import { useState, type FormEvent, type KeyboardEvent } from "react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";

/** Text field + send. Calls onTyping while the user types. */
export function Composer({
  disabled,
  onSend,
  onTyping,
  placeholder = "Сообщение…",
}: {
  disabled?: boolean;
  onSend: (body: string) => Promise<void> | void;
  onTyping?: () => void;
  placeholder?: string;
}) {
  const [value, setValue] = useState("");
  const [busy, setBusy] = useState(false);

  const submit = async (event?: FormEvent) => {
    event?.preventDefault();
    const body = value.trim();
    if (!body || busy || disabled) {
      return;
    }
    setBusy(true);
    try {
      await onSend(body);
      setValue("");
    } catch {
      // The caller reports the error and the text stays in the field for a retry.
    } finally {
      setBusy(false);
    }
  };

  const onKeyDown = (event: KeyboardEvent<HTMLInputElement>) => {
    if (event.key === "Enter" && !event.shiftKey) {
      event.preventDefault();
      void submit();
    }
  };

  return (
    <form className="flex gap-2" onSubmit={(e) => void submit(e)}>
      <Input
        value={value}
        disabled={disabled || busy}
        placeholder={placeholder}
        onChange={(e) => {
          setValue(e.target.value);
          onTyping?.();
        }}
        onKeyDown={onKeyDown}
        aria-label="Текст сообщения"
      />
      <Button type="submit" disabled={disabled || busy || !value.trim()}>
        Отправить
      </Button>
    </form>
  );
}
