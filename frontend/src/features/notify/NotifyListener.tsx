import { useEffect } from "react";
import { EnvelopeCodec } from "@dim/rt";
import { useRealtime } from "@/realtime/react";
import { useShowToast } from "@/components/feedback/Toaster";
import { ToastSchema } from "@/gen/sandbox/notify/v1/notify_pb";

const EVENT_NAME = "notify";
const codec = EnvelopeCodec.of(ToastSchema);

/** Shows every toast that the server pushes to this user. Renders nothing. */
export function NotifyListener() {
  const realtime = useRealtime();
  const show = useShowToast();

  useEffect(() => {
    const channel = realtime.userChannel();
    return channel.bind(EVENT_NAME, (event) => {
      try {
        show(codec.unpackAs(ToastSchema, event.envelope).text);
      } catch (error) {
        console.error("notify: the toast could not be read", error);
      }
    });
  }, [realtime, show]);
  return null;
}
