/** Shows who is typing. Empty names hide the row. */
export function TypingIndicator({ names }: { names: string[] }) {
  if (names.length === 0) {
    return null;
  }
  const label =
    names.length === 1 ? `${names[0]} печатает…` : names.length === 2 ? `${names[0]} и ${names[1]} печатают…` : `${names.length} человек печатают…`;
  return <p className="min-h-5 text-xs text-muted-foreground">{label}</p>;
}
