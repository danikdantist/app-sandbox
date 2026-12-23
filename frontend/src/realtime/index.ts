/** Re-export the shared browser client; React/OIDC adapters live beside this file. */

export {
  ChannelName,
  EnvelopeCodec,
  EnvelopeTypeMismatchError,
  PresenceChannel,
  PresenceMember,
  PresenceSnapshot,
  RealtimeChannel,
  RealtimeClient,
  UnknownEnvelopeTypeError,
  type ChannelClass,
  type ConnectionState,
  type RealtimeEvent,
  type RealtimeOptions,
  type SocketFactory,
  type SocketLike,
  type TokenSource,
  type TopicParams,
} from "@dim/rt";
