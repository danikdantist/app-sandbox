///Shorthand for `OwnedView<ListRoomsRequestView<'static>>`.
pub type OwnedListRoomsRequestView = ::buffa::view::OwnedView<
    crate::proto::sandbox::chat::v1::__buffa::view::ListRoomsRequestView<'static>,
>;
///Shorthand for `OwnedView<ListRoomsResponseView<'static>>`.
pub type OwnedListRoomsResponseView = ::buffa::view::OwnedView<
    crate::proto::sandbox::chat::v1::__buffa::view::ListRoomsResponseView<'static>,
>;
///Shorthand for `OwnedView<CreateRoomRequestView<'static>>`.
pub type OwnedCreateRoomRequestView = ::buffa::view::OwnedView<
    crate::proto::sandbox::chat::v1::__buffa::view::CreateRoomRequestView<'static>,
>;
///Shorthand for `OwnedView<CreateRoomResponseView<'static>>`.
pub type OwnedCreateRoomResponseView = ::buffa::view::OwnedView<
    crate::proto::sandbox::chat::v1::__buffa::view::CreateRoomResponseView<'static>,
>;
///Shorthand for `OwnedView<ListDmsRequestView<'static>>`.
pub type OwnedListDmsRequestView = ::buffa::view::OwnedView<
    crate::proto::sandbox::chat::v1::__buffa::view::ListDmsRequestView<'static>,
>;
///Shorthand for `OwnedView<ListDmsResponseView<'static>>`.
pub type OwnedListDmsResponseView = ::buffa::view::OwnedView<
    crate::proto::sandbox::chat::v1::__buffa::view::ListDmsResponseView<'static>,
>;
///Shorthand for `OwnedView<OpenDmRequestView<'static>>`.
pub type OwnedOpenDmRequestView = ::buffa::view::OwnedView<
    crate::proto::sandbox::chat::v1::__buffa::view::OpenDmRequestView<'static>,
>;
///Shorthand for `OwnedView<OpenDmResponseView<'static>>`.
pub type OwnedOpenDmResponseView = ::buffa::view::OwnedView<
    crate::proto::sandbox::chat::v1::__buffa::view::OpenDmResponseView<'static>,
>;
///Shorthand for `OwnedView<AuthorizeTopicRequestView<'static>>`.
pub type OwnedAuthorizeTopicRequestView = ::buffa::view::OwnedView<
    crate::proto::sandbox::chat::v1::__buffa::view::AuthorizeTopicRequestView<'static>,
>;
///Shorthand for `OwnedView<AuthorizeTopicResponseView<'static>>`.
pub type OwnedAuthorizeTopicResponseView = ::buffa::view::OwnedView<
    crate::proto::sandbox::chat::v1::__buffa::view::AuthorizeTopicResponseView<'static>,
>;
///Shorthand for `OwnedView<ListMessagesRequestView<'static>>`.
pub type OwnedListMessagesRequestView = ::buffa::view::OwnedView<
    crate::proto::sandbox::chat::v1::__buffa::view::ListMessagesRequestView<'static>,
>;
///Shorthand for `OwnedView<ListMessagesResponseView<'static>>`.
pub type OwnedListMessagesResponseView = ::buffa::view::OwnedView<
    crate::proto::sandbox::chat::v1::__buffa::view::ListMessagesResponseView<'static>,
>;
///Shorthand for `OwnedView<SendMessageRequestView<'static>>`.
pub type OwnedSendMessageRequestView = ::buffa::view::OwnedView<
    crate::proto::sandbox::chat::v1::__buffa::view::SendMessageRequestView<'static>,
>;
///Shorthand for `OwnedView<SendMessageResponseView<'static>>`.
pub type OwnedSendMessageResponseView = ::buffa::view::OwnedView<
    crate::proto::sandbox::chat::v1::__buffa::view::SendMessageResponseView<'static>,
>;
///Shorthand for `OwnedView<GetProfileRequestView<'static>>`.
pub type OwnedGetProfileRequestView = ::buffa::view::OwnedView<
    crate::proto::sandbox::chat::v1::__buffa::view::GetProfileRequestView<'static>,
>;
///Shorthand for `OwnedView<GetProfileResponseView<'static>>`.
pub type OwnedGetProfileResponseView = ::buffa::view::OwnedView<
    crate::proto::sandbox::chat::v1::__buffa::view::GetProfileResponseView<'static>,
>;
///Shorthand for `OwnedView<SetNicknameRequestView<'static>>`.
pub type OwnedSetNicknameRequestView = ::buffa::view::OwnedView<
    crate::proto::sandbox::chat::v1::__buffa::view::SetNicknameRequestView<'static>,
>;
///Shorthand for `OwnedView<SetNicknameResponseView<'static>>`.
pub type OwnedSetNicknameResponseView = ::buffa::view::OwnedView<
    crate::proto::sandbox::chat::v1::__buffa::view::SetNicknameResponseView<'static>,
>;
///Shorthand for `OwnedView<GetProfilesRequestView<'static>>`.
pub type OwnedGetProfilesRequestView = ::buffa::view::OwnedView<
    crate::proto::sandbox::chat::v1::__buffa::view::GetProfilesRequestView<'static>,
>;
///Shorthand for `OwnedView<GetProfilesResponseView<'static>>`.
pub type OwnedGetProfilesResponseView = ::buffa::view::OwnedView<
    crate::proto::sandbox::chat::v1::__buffa::view::GetProfilesResponseView<'static>,
>;
impl ::connectrpc::Encodable<crate::proto::sandbox::chat::v1::ListRoomsResponse>
for crate::proto::sandbox::chat::v1::__buffa::view::ListRoomsResponseView<'_> {
    fn encode(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::buffa::bytes::Bytes, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body(self, codec)
    }
}
impl ::connectrpc::Encodable<crate::proto::sandbox::chat::v1::ListRoomsResponse>
for ::buffa::view::OwnedView<
    crate::proto::sandbox::chat::v1::__buffa::view::ListRoomsResponseView<'static>,
> {
    fn encode(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::buffa::bytes::Bytes, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body(self.reborrow(), codec)
    }
    /// An `OwnedView` still holds the buffer it was decoded from, so
    /// its large fields can be handed to the response body by
    /// reference count instead of copied. The bare view impl above
    /// cannot do this: it has borrows but no buffer to name.
    fn encode_segments(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::connectrpc::EncodedBody, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body_segments(
            self.reborrow(),
            self.bytes(),
            codec,
        )
    }
}
impl ::connectrpc::Encodable<crate::proto::sandbox::chat::v1::CreateRoomResponse>
for crate::proto::sandbox::chat::v1::__buffa::view::CreateRoomResponseView<'_> {
    fn encode(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::buffa::bytes::Bytes, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body(self, codec)
    }
}
impl ::connectrpc::Encodable<crate::proto::sandbox::chat::v1::CreateRoomResponse>
for ::buffa::view::OwnedView<
    crate::proto::sandbox::chat::v1::__buffa::view::CreateRoomResponseView<'static>,
> {
    fn encode(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::buffa::bytes::Bytes, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body(self.reborrow(), codec)
    }
    /// An `OwnedView` still holds the buffer it was decoded from, so
    /// its large fields can be handed to the response body by
    /// reference count instead of copied. The bare view impl above
    /// cannot do this: it has borrows but no buffer to name.
    fn encode_segments(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::connectrpc::EncodedBody, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body_segments(
            self.reborrow(),
            self.bytes(),
            codec,
        )
    }
}
impl ::connectrpc::Encodable<crate::proto::sandbox::chat::v1::ListDmsResponse>
for crate::proto::sandbox::chat::v1::__buffa::view::ListDmsResponseView<'_> {
    fn encode(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::buffa::bytes::Bytes, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body(self, codec)
    }
}
impl ::connectrpc::Encodable<crate::proto::sandbox::chat::v1::ListDmsResponse>
for ::buffa::view::OwnedView<
    crate::proto::sandbox::chat::v1::__buffa::view::ListDmsResponseView<'static>,
> {
    fn encode(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::buffa::bytes::Bytes, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body(self.reborrow(), codec)
    }
    /// An `OwnedView` still holds the buffer it was decoded from, so
    /// its large fields can be handed to the response body by
    /// reference count instead of copied. The bare view impl above
    /// cannot do this: it has borrows but no buffer to name.
    fn encode_segments(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::connectrpc::EncodedBody, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body_segments(
            self.reborrow(),
            self.bytes(),
            codec,
        )
    }
}
impl ::connectrpc::Encodable<crate::proto::sandbox::chat::v1::OpenDmResponse>
for crate::proto::sandbox::chat::v1::__buffa::view::OpenDmResponseView<'_> {
    fn encode(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::buffa::bytes::Bytes, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body(self, codec)
    }
}
impl ::connectrpc::Encodable<crate::proto::sandbox::chat::v1::OpenDmResponse>
for ::buffa::view::OwnedView<
    crate::proto::sandbox::chat::v1::__buffa::view::OpenDmResponseView<'static>,
> {
    fn encode(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::buffa::bytes::Bytes, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body(self.reborrow(), codec)
    }
    /// An `OwnedView` still holds the buffer it was decoded from, so
    /// its large fields can be handed to the response body by
    /// reference count instead of copied. The bare view impl above
    /// cannot do this: it has borrows but no buffer to name.
    fn encode_segments(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::connectrpc::EncodedBody, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body_segments(
            self.reborrow(),
            self.bytes(),
            codec,
        )
    }
}
impl ::connectrpc::Encodable<crate::proto::sandbox::chat::v1::AuthorizeTopicResponse>
for crate::proto::sandbox::chat::v1::__buffa::view::AuthorizeTopicResponseView<'_> {
    fn encode(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::buffa::bytes::Bytes, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body(self, codec)
    }
}
impl ::connectrpc::Encodable<crate::proto::sandbox::chat::v1::AuthorizeTopicResponse>
for ::buffa::view::OwnedView<
    crate::proto::sandbox::chat::v1::__buffa::view::AuthorizeTopicResponseView<'static>,
> {
    fn encode(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::buffa::bytes::Bytes, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body(self.reborrow(), codec)
    }
    /// An `OwnedView` still holds the buffer it was decoded from, so
    /// its large fields can be handed to the response body by
    /// reference count instead of copied. The bare view impl above
    /// cannot do this: it has borrows but no buffer to name.
    fn encode_segments(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::connectrpc::EncodedBody, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body_segments(
            self.reborrow(),
            self.bytes(),
            codec,
        )
    }
}
impl ::connectrpc::Encodable<crate::proto::sandbox::chat::v1::ListMessagesResponse>
for crate::proto::sandbox::chat::v1::__buffa::view::ListMessagesResponseView<'_> {
    fn encode(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::buffa::bytes::Bytes, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body(self, codec)
    }
}
impl ::connectrpc::Encodable<crate::proto::sandbox::chat::v1::ListMessagesResponse>
for ::buffa::view::OwnedView<
    crate::proto::sandbox::chat::v1::__buffa::view::ListMessagesResponseView<'static>,
> {
    fn encode(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::buffa::bytes::Bytes, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body(self.reborrow(), codec)
    }
    /// An `OwnedView` still holds the buffer it was decoded from, so
    /// its large fields can be handed to the response body by
    /// reference count instead of copied. The bare view impl above
    /// cannot do this: it has borrows but no buffer to name.
    fn encode_segments(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::connectrpc::EncodedBody, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body_segments(
            self.reborrow(),
            self.bytes(),
            codec,
        )
    }
}
impl ::connectrpc::Encodable<crate::proto::sandbox::chat::v1::SendMessageResponse>
for crate::proto::sandbox::chat::v1::__buffa::view::SendMessageResponseView<'_> {
    fn encode(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::buffa::bytes::Bytes, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body(self, codec)
    }
}
impl ::connectrpc::Encodable<crate::proto::sandbox::chat::v1::SendMessageResponse>
for ::buffa::view::OwnedView<
    crate::proto::sandbox::chat::v1::__buffa::view::SendMessageResponseView<'static>,
> {
    fn encode(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::buffa::bytes::Bytes, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body(self.reborrow(), codec)
    }
    /// An `OwnedView` still holds the buffer it was decoded from, so
    /// its large fields can be handed to the response body by
    /// reference count instead of copied. The bare view impl above
    /// cannot do this: it has borrows but no buffer to name.
    fn encode_segments(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::connectrpc::EncodedBody, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body_segments(
            self.reborrow(),
            self.bytes(),
            codec,
        )
    }
}
impl ::connectrpc::Encodable<crate::proto::sandbox::chat::v1::GetProfileResponse>
for crate::proto::sandbox::chat::v1::__buffa::view::GetProfileResponseView<'_> {
    fn encode(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::buffa::bytes::Bytes, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body(self, codec)
    }
}
impl ::connectrpc::Encodable<crate::proto::sandbox::chat::v1::GetProfileResponse>
for ::buffa::view::OwnedView<
    crate::proto::sandbox::chat::v1::__buffa::view::GetProfileResponseView<'static>,
> {
    fn encode(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::buffa::bytes::Bytes, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body(self.reborrow(), codec)
    }
    /// An `OwnedView` still holds the buffer it was decoded from, so
    /// its large fields can be handed to the response body by
    /// reference count instead of copied. The bare view impl above
    /// cannot do this: it has borrows but no buffer to name.
    fn encode_segments(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::connectrpc::EncodedBody, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body_segments(
            self.reborrow(),
            self.bytes(),
            codec,
        )
    }
}
impl ::connectrpc::Encodable<crate::proto::sandbox::chat::v1::SetNicknameResponse>
for crate::proto::sandbox::chat::v1::__buffa::view::SetNicknameResponseView<'_> {
    fn encode(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::buffa::bytes::Bytes, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body(self, codec)
    }
}
impl ::connectrpc::Encodable<crate::proto::sandbox::chat::v1::SetNicknameResponse>
for ::buffa::view::OwnedView<
    crate::proto::sandbox::chat::v1::__buffa::view::SetNicknameResponseView<'static>,
> {
    fn encode(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::buffa::bytes::Bytes, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body(self.reborrow(), codec)
    }
    /// An `OwnedView` still holds the buffer it was decoded from, so
    /// its large fields can be handed to the response body by
    /// reference count instead of copied. The bare view impl above
    /// cannot do this: it has borrows but no buffer to name.
    fn encode_segments(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::connectrpc::EncodedBody, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body_segments(
            self.reborrow(),
            self.bytes(),
            codec,
        )
    }
}
impl ::connectrpc::Encodable<crate::proto::sandbox::chat::v1::GetProfilesResponse>
for crate::proto::sandbox::chat::v1::__buffa::view::GetProfilesResponseView<'_> {
    fn encode(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::buffa::bytes::Bytes, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body(self, codec)
    }
}
impl ::connectrpc::Encodable<crate::proto::sandbox::chat::v1::GetProfilesResponse>
for ::buffa::view::OwnedView<
    crate::proto::sandbox::chat::v1::__buffa::view::GetProfilesResponseView<'static>,
> {
    fn encode(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::buffa::bytes::Bytes, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body(self.reborrow(), codec)
    }
    /// An `OwnedView` still holds the buffer it was decoded from, so
    /// its large fields can be handed to the response body by
    /// reference count instead of copied. The bare view impl above
    /// cannot do this: it has borrows but no buffer to name.
    fn encode_segments(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::connectrpc::EncodedBody, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body_segments(
            self.reborrow(),
            self.bytes(),
            codec,
        )
    }
}
/// Full service name for this service.
pub const CHAT_SERVICE_NAME: &str = "sandbox.chat.v1.Chat";
/// Static [`Spec`](::connectrpc::Spec) for the `ListRooms` RPC, as seen by the server; the generated client passes it with [`origin`](::connectrpc::Spec::origin) `Client` (compare across sides with [`Spec::same_method`](::connectrpc::Spec::same_method)).
pub const CHAT_LIST_ROOMS_SPEC: ::connectrpc::Spec = ::connectrpc::Spec::server(
        "/sandbox.chat.v1.Chat/ListRooms",
        ::connectrpc::StreamType::Unary,
    )
    .with_idempotency_level(::connectrpc::IdempotencyLevel::Unknown);
/// Static [`Spec`](::connectrpc::Spec) for the `CreateRoom` RPC, as seen by the server; the generated client passes it with [`origin`](::connectrpc::Spec::origin) `Client` (compare across sides with [`Spec::same_method`](::connectrpc::Spec::same_method)).
pub const CHAT_CREATE_ROOM_SPEC: ::connectrpc::Spec = ::connectrpc::Spec::server(
        "/sandbox.chat.v1.Chat/CreateRoom",
        ::connectrpc::StreamType::Unary,
    )
    .with_idempotency_level(::connectrpc::IdempotencyLevel::Unknown);
/// Static [`Spec`](::connectrpc::Spec) for the `ListDms` RPC, as seen by the server; the generated client passes it with [`origin`](::connectrpc::Spec::origin) `Client` (compare across sides with [`Spec::same_method`](::connectrpc::Spec::same_method)).
pub const CHAT_LIST_DMS_SPEC: ::connectrpc::Spec = ::connectrpc::Spec::server(
        "/sandbox.chat.v1.Chat/ListDms",
        ::connectrpc::StreamType::Unary,
    )
    .with_idempotency_level(::connectrpc::IdempotencyLevel::Unknown);
/// Static [`Spec`](::connectrpc::Spec) for the `OpenDm` RPC, as seen by the server; the generated client passes it with [`origin`](::connectrpc::Spec::origin) `Client` (compare across sides with [`Spec::same_method`](::connectrpc::Spec::same_method)).
pub const CHAT_OPEN_DM_SPEC: ::connectrpc::Spec = ::connectrpc::Spec::server(
        "/sandbox.chat.v1.Chat/OpenDm",
        ::connectrpc::StreamType::Unary,
    )
    .with_idempotency_level(::connectrpc::IdempotencyLevel::Unknown);
/// Static [`Spec`](::connectrpc::Spec) for the `AuthorizeTopic` RPC, as seen by the server; the generated client passes it with [`origin`](::connectrpc::Spec::origin) `Client` (compare across sides with [`Spec::same_method`](::connectrpc::Spec::same_method)).
pub const CHAT_AUTHORIZE_TOPIC_SPEC: ::connectrpc::Spec = ::connectrpc::Spec::server(
        "/sandbox.chat.v1.Chat/AuthorizeTopic",
        ::connectrpc::StreamType::Unary,
    )
    .with_idempotency_level(::connectrpc::IdempotencyLevel::Unknown);
/// Static [`Spec`](::connectrpc::Spec) for the `ListMessages` RPC, as seen by the server; the generated client passes it with [`origin`](::connectrpc::Spec::origin) `Client` (compare across sides with [`Spec::same_method`](::connectrpc::Spec::same_method)).
pub const CHAT_LIST_MESSAGES_SPEC: ::connectrpc::Spec = ::connectrpc::Spec::server(
        "/sandbox.chat.v1.Chat/ListMessages",
        ::connectrpc::StreamType::Unary,
    )
    .with_idempotency_level(::connectrpc::IdempotencyLevel::Unknown);
/// Static [`Spec`](::connectrpc::Spec) for the `SendMessage` RPC, as seen by the server; the generated client passes it with [`origin`](::connectrpc::Spec::origin) `Client` (compare across sides with [`Spec::same_method`](::connectrpc::Spec::same_method)).
pub const CHAT_SEND_MESSAGE_SPEC: ::connectrpc::Spec = ::connectrpc::Spec::server(
        "/sandbox.chat.v1.Chat/SendMessage",
        ::connectrpc::StreamType::Unary,
    )
    .with_idempotency_level(::connectrpc::IdempotencyLevel::Unknown);
/// Static [`Spec`](::connectrpc::Spec) for the `GetProfile` RPC, as seen by the server; the generated client passes it with [`origin`](::connectrpc::Spec::origin) `Client` (compare across sides with [`Spec::same_method`](::connectrpc::Spec::same_method)).
pub const CHAT_GET_PROFILE_SPEC: ::connectrpc::Spec = ::connectrpc::Spec::server(
        "/sandbox.chat.v1.Chat/GetProfile",
        ::connectrpc::StreamType::Unary,
    )
    .with_idempotency_level(::connectrpc::IdempotencyLevel::Unknown);
/// Static [`Spec`](::connectrpc::Spec) for the `SetNickname` RPC, as seen by the server; the generated client passes it with [`origin`](::connectrpc::Spec::origin) `Client` (compare across sides with [`Spec::same_method`](::connectrpc::Spec::same_method)).
pub const CHAT_SET_NICKNAME_SPEC: ::connectrpc::Spec = ::connectrpc::Spec::server(
        "/sandbox.chat.v1.Chat/SetNickname",
        ::connectrpc::StreamType::Unary,
    )
    .with_idempotency_level(::connectrpc::IdempotencyLevel::Unknown);
/// Static [`Spec`](::connectrpc::Spec) for the `GetProfiles` RPC, as seen by the server; the generated client passes it with [`origin`](::connectrpc::Spec::origin) `Client` (compare across sides with [`Spec::same_method`](::connectrpc::Spec::same_method)).
pub const CHAT_GET_PROFILES_SPEC: ::connectrpc::Spec = ::connectrpc::Spec::server(
        "/sandbox.chat.v1.Chat/GetProfiles",
        ::connectrpc::StreamType::Unary,
    )
    .with_idempotency_level(::connectrpc::IdempotencyLevel::Unknown);
/// Chat is open rooms and 1:1 DMs. History lives in Postgres; delivery goes through ws-common.
///
/// # Implementing handlers
///
/// Implement methods with plain `async fn`; the returned future satisfies
/// the `Send` bound automatically.
///
/// **Unary and server-streaming requests** arrive as
/// [`ServiceRequest<'_, Req>`](::connectrpc::ServiceRequest): a zero-copy
/// view of the request plus its body, valid for the duration of the call.
/// Fields are read directly (`request.name` is a `&str` into the decoded
/// buffer) and the borrow may be held across `.await` points. Anything
/// that must outlive the call — `tokio::spawn`, channels, server state,
/// or data captured by a returned response stream — takes owned data:
/// call `request.to_owned_message()` (or copy the specific fields)
/// first.
///
/// **Client-streaming and bidi requests** arrive as
/// [`InboundStream<Req>`](::connectrpc::InboundStream) — a
/// `ServiceStream` of [`StreamMessage`](::connectrpc::StreamMessage)s.
/// Each item owns its decoded buffer and is `Send + 'static`, so items
/// can be buffered or moved into spawned tasks; read fields zero-copy
/// through the generated accessor methods (`item.name()`) or `.view()`,
/// convert with `.to_owned_message()`, or yield an item back unchanged —
/// `StreamMessage<M>` implements `Encodable<M>`.
///
/// Request types resolved through `extern_path` (e.g. well-known types
/// from another crate) use the same wrappers; the crate that owns the
/// type must be generated with buffa ≥ 0.9.0 and views enabled so the
/// backing `HasMessageView` impl exists.
///
/// The `impl Encodable<Out>` return bound accepts the owned `Out`, the
/// generated `OutView<'_>` / `OwnedOutView`,
/// [`MaybeBorrowed`](::connectrpc::MaybeBorrowed), or
/// [`PreEncoded`](::connectrpc::PreEncoded) for handlers that encode a
/// non-`'static` view internally and pass the bytes across the handler
/// boundary. View bodies are not emitted for output types mapped via
/// `extern_path` (the impl would be an orphan); return owned for
/// WKT/extern outputs.
///
/// Server-streaming and bidi-streaming methods return
/// `ServiceStream<impl Encodable<Out> + Send + use<Self>>`. The
/// `use<Self>` precise-capturing clause excludes `&self`'s lifetime and
/// the request's lifetime (unary methods use `use<'a, Self>` and may
/// borrow from `&self`), so stream items must be `'static` and cannot
/// borrow from the request. To stream view-encoded data, encode each
/// item inside the stream body and yield
/// [`PreEncoded`](::connectrpc::PreEncoded) — see its `# Streaming
/// example` doc.
#[allow(clippy::type_complexity)]
pub trait Chat: Send + Sync + 'static {
    /// Handle the ListRooms RPC.
    ///
    /// `'a` lets the response body borrow from `&self` (e.g. server-resident state).
    ///
    /// `request` is borrowed from the request body and is valid for the
    /// duration of the call; message fields are read directly on it
    /// (zero-copy). The response cannot borrow from `request` — use
    /// `.to_owned_message()` (or copy the specific fields) for anything
    /// returned, stored, or moved into `tokio::spawn`.
    fn list_rooms<'a>(
        &'a self,
        ctx: ::connectrpc::RequestContext,
        request: ::connectrpc::ServiceRequest<
            '_,
            crate::proto::sandbox::chat::v1::ListRoomsRequest,
        >,
    ) -> impl ::std::future::Future<
        Output = ::connectrpc::ServiceResult<
            impl ::connectrpc::Encodable<
                crate::proto::sandbox::chat::v1::ListRoomsResponse,
            > + Send + use<'a, Self>,
        >,
    > + Send;
    /// Handle the CreateRoom RPC.
    ///
    /// `'a` lets the response body borrow from `&self` (e.g. server-resident state).
    ///
    /// `request` is borrowed from the request body and is valid for the
    /// duration of the call; message fields are read directly on it
    /// (zero-copy). The response cannot borrow from `request` — use
    /// `.to_owned_message()` (or copy the specific fields) for anything
    /// returned, stored, or moved into `tokio::spawn`.
    fn create_room<'a>(
        &'a self,
        ctx: ::connectrpc::RequestContext,
        request: ::connectrpc::ServiceRequest<
            '_,
            crate::proto::sandbox::chat::v1::CreateRoomRequest,
        >,
    ) -> impl ::std::future::Future<
        Output = ::connectrpc::ServiceResult<
            impl ::connectrpc::Encodable<
                crate::proto::sandbox::chat::v1::CreateRoomResponse,
            > + Send + use<'a, Self>,
        >,
    > + Send;
    /// Handle the ListDms RPC.
    ///
    /// `'a` lets the response body borrow from `&self` (e.g. server-resident state).
    ///
    /// `request` is borrowed from the request body and is valid for the
    /// duration of the call; message fields are read directly on it
    /// (zero-copy). The response cannot borrow from `request` — use
    /// `.to_owned_message()` (or copy the specific fields) for anything
    /// returned, stored, or moved into `tokio::spawn`.
    fn list_dms<'a>(
        &'a self,
        ctx: ::connectrpc::RequestContext,
        request: ::connectrpc::ServiceRequest<
            '_,
            crate::proto::sandbox::chat::v1::ListDmsRequest,
        >,
    ) -> impl ::std::future::Future<
        Output = ::connectrpc::ServiceResult<
            impl ::connectrpc::Encodable<
                crate::proto::sandbox::chat::v1::ListDmsResponse,
            > + Send + use<'a, Self>,
        >,
    > + Send;
    /// OpenDm finds or creates the private conversation with other_user_id.
    ///
    /// `'a` lets the response body borrow from `&self` (e.g. server-resident state).
    ///
    /// `request` is borrowed from the request body and is valid for the
    /// duration of the call; message fields are read directly on it
    /// (zero-copy). The response cannot borrow from `request` — use
    /// `.to_owned_message()` (or copy the specific fields) for anything
    /// returned, stored, or moved into `tokio::spawn`.
    fn open_dm<'a>(
        &'a self,
        ctx: ::connectrpc::RequestContext,
        request: ::connectrpc::ServiceRequest<
            '_,
            crate::proto::sandbox::chat::v1::OpenDmRequest,
        >,
    ) -> impl ::std::future::Future<
        Output = ::connectrpc::ServiceResult<
            impl ::connectrpc::Encodable<
                crate::proto::sandbox::chat::v1::OpenDmResponse,
            > + Send + use<'a, Self>,
        >,
    > + Send;
    /// AuthorizeTopic returns an HMAC ticket for Subscribe on the room/dm private or presence topic.
    ///
    /// `'a` lets the response body borrow from `&self` (e.g. server-resident state).
    ///
    /// `request` is borrowed from the request body and is valid for the
    /// duration of the call; message fields are read directly on it
    /// (zero-copy). The response cannot borrow from `request` — use
    /// `.to_owned_message()` (or copy the specific fields) for anything
    /// returned, stored, or moved into `tokio::spawn`.
    fn authorize_topic<'a>(
        &'a self,
        ctx: ::connectrpc::RequestContext,
        request: ::connectrpc::ServiceRequest<
            '_,
            crate::proto::sandbox::chat::v1::AuthorizeTopicRequest,
        >,
    ) -> impl ::std::future::Future<
        Output = ::connectrpc::ServiceResult<
            impl ::connectrpc::Encodable<
                crate::proto::sandbox::chat::v1::AuthorizeTopicResponse,
            > + Send + use<'a, Self>,
        >,
    > + Send;
    /// Handle the ListMessages RPC.
    ///
    /// `'a` lets the response body borrow from `&self` (e.g. server-resident state).
    ///
    /// `request` is borrowed from the request body and is valid for the
    /// duration of the call; message fields are read directly on it
    /// (zero-copy). The response cannot borrow from `request` — use
    /// `.to_owned_message()` (or copy the specific fields) for anything
    /// returned, stored, or moved into `tokio::spawn`.
    fn list_messages<'a>(
        &'a self,
        ctx: ::connectrpc::RequestContext,
        request: ::connectrpc::ServiceRequest<
            '_,
            crate::proto::sandbox::chat::v1::ListMessagesRequest,
        >,
    ) -> impl ::std::future::Future<
        Output = ::connectrpc::ServiceResult<
            impl ::connectrpc::Encodable<
                crate::proto::sandbox::chat::v1::ListMessagesResponse,
            > + Send + use<'a, Self>,
        >,
    > + Send;
    /// Handle the SendMessage RPC.
    ///
    /// `'a` lets the response body borrow from `&self` (e.g. server-resident state).
    ///
    /// `request` is borrowed from the request body and is valid for the
    /// duration of the call; message fields are read directly on it
    /// (zero-copy). The response cannot borrow from `request` — use
    /// `.to_owned_message()` (or copy the specific fields) for anything
    /// returned, stored, or moved into `tokio::spawn`.
    fn send_message<'a>(
        &'a self,
        ctx: ::connectrpc::RequestContext,
        request: ::connectrpc::ServiceRequest<
            '_,
            crate::proto::sandbox::chat::v1::SendMessageRequest,
        >,
    ) -> impl ::std::future::Future<
        Output = ::connectrpc::ServiceResult<
            impl ::connectrpc::Encodable<
                crate::proto::sandbox::chat::v1::SendMessageResponse,
            > + Send + use<'a, Self>,
        >,
    > + Send;
    /// GetProfile returns the caller's chat profile. Nickname is empty until the user sets one.
    ///
    /// `'a` lets the response body borrow from `&self` (e.g. server-resident state).
    ///
    /// `request` is borrowed from the request body and is valid for the
    /// duration of the call; message fields are read directly on it
    /// (zero-copy). The response cannot borrow from `request` — use
    /// `.to_owned_message()` (or copy the specific fields) for anything
    /// returned, stored, or moved into `tokio::spawn`.
    fn get_profile<'a>(
        &'a self,
        ctx: ::connectrpc::RequestContext,
        request: ::connectrpc::ServiceRequest<
            '_,
            crate::proto::sandbox::chat::v1::GetProfileRequest,
        >,
    ) -> impl ::std::future::Future<
        Output = ::connectrpc::ServiceResult<
            impl ::connectrpc::Encodable<
                crate::proto::sandbox::chat::v1::GetProfileResponse,
            > + Send + use<'a, Self>,
        >,
    > + Send;
    /// SetNickname sets the caller's nickname, the name shown on their messages in chat.
    ///
    /// `'a` lets the response body borrow from `&self` (e.g. server-resident state).
    ///
    /// `request` is borrowed from the request body and is valid for the
    /// duration of the call; message fields are read directly on it
    /// (zero-copy). The response cannot borrow from `request` — use
    /// `.to_owned_message()` (or copy the specific fields) for anything
    /// returned, stored, or moved into `tokio::spawn`.
    fn set_nickname<'a>(
        &'a self,
        ctx: ::connectrpc::RequestContext,
        request: ::connectrpc::ServiceRequest<
            '_,
            crate::proto::sandbox::chat::v1::SetNicknameRequest,
        >,
    ) -> impl ::std::future::Future<
        Output = ::connectrpc::ServiceResult<
            impl ::connectrpc::Encodable<
                crate::proto::sandbox::chat::v1::SetNicknameResponse,
            > + Send + use<'a, Self>,
        >,
    > + Send;
    /// GetProfiles returns the nicknames of many users at once. Unknown users get an empty nickname.
    ///
    /// `'a` lets the response body borrow from `&self` (e.g. server-resident state).
    ///
    /// `request` is borrowed from the request body and is valid for the
    /// duration of the call; message fields are read directly on it
    /// (zero-copy). The response cannot borrow from `request` — use
    /// `.to_owned_message()` (or copy the specific fields) for anything
    /// returned, stored, or moved into `tokio::spawn`.
    fn get_profiles<'a>(
        &'a self,
        ctx: ::connectrpc::RequestContext,
        request: ::connectrpc::ServiceRequest<
            '_,
            crate::proto::sandbox::chat::v1::GetProfilesRequest,
        >,
    ) -> impl ::std::future::Future<
        Output = ::connectrpc::ServiceResult<
            impl ::connectrpc::Encodable<
                crate::proto::sandbox::chat::v1::GetProfilesResponse,
            > + Send + use<'a, Self>,
        >,
    > + Send;
}
/// Extension trait for registering a service implementation with a Router.
///
/// This trait is automatically implemented for all types that implement the service trait.
/// Prefer [`Router::add_service`](::connectrpc::Router::add_service) for
/// top-down registration; `register` remains available for compatibility
/// and cases where the service-first call shape is more convenient.
///
/// # Example
///
/// ```rust,ignore
/// use std::sync::Arc;
///
/// let service = Arc::new(MyServiceImpl);
/// let router = service.register(Router::new());
/// ```
pub trait ChatExt: Chat {
    /// Register this service implementation with a Router.
    ///
    /// Takes ownership of the `Arc<Self>` and returns a new Router with
    /// this service's methods registered.
    fn register(
        self: ::std::sync::Arc<Self>,
        router: ::connectrpc::Router,
    ) -> ::connectrpc::Router;
}
impl<S: Chat> ChatExt for S {
    fn register(
        self: ::std::sync::Arc<Self>,
        router: ::connectrpc::Router,
    ) -> ::connectrpc::Router {
        router
            .route_view(
                CHAT_SERVICE_NAME,
                "ListRooms",
                {
                    let svc = ::std::sync::Arc::clone(&self);
                    ::connectrpc::view_handler_fn(move |
                        ctx,
                        req: ::buffa::view::OwnedView<
                            crate::proto::sandbox::chat::v1::__buffa::view::ListRoomsRequestView<
                                'static,
                            >,
                        >,
                        format|
                    {
                        let svc = ::std::sync::Arc::clone(&svc);
                        async move {
                            let sreq = ::connectrpc::ServiceRequest::<
                                crate::proto::sandbox::chat::v1::ListRoomsRequest,
                            >::from_parts(req.reborrow(), req.bytes());
                            svc.list_rooms(ctx, sreq)
                                .await?
                                .encode::<
                                    crate::proto::sandbox::chat::v1::ListRoomsResponse,
                                >(format)
                        }
                    })
                },
            )
            .with_spec(CHAT_LIST_ROOMS_SPEC)
            .route_view(
                CHAT_SERVICE_NAME,
                "CreateRoom",
                {
                    let svc = ::std::sync::Arc::clone(&self);
                    ::connectrpc::view_handler_fn(move |
                        ctx,
                        req: ::buffa::view::OwnedView<
                            crate::proto::sandbox::chat::v1::__buffa::view::CreateRoomRequestView<
                                'static,
                            >,
                        >,
                        format|
                    {
                        let svc = ::std::sync::Arc::clone(&svc);
                        async move {
                            let sreq = ::connectrpc::ServiceRequest::<
                                crate::proto::sandbox::chat::v1::CreateRoomRequest,
                            >::from_parts(req.reborrow(), req.bytes());
                            svc.create_room(ctx, sreq)
                                .await?
                                .encode::<
                                    crate::proto::sandbox::chat::v1::CreateRoomResponse,
                                >(format)
                        }
                    })
                },
            )
            .with_spec(CHAT_CREATE_ROOM_SPEC)
            .route_view(
                CHAT_SERVICE_NAME,
                "ListDms",
                {
                    let svc = ::std::sync::Arc::clone(&self);
                    ::connectrpc::view_handler_fn(move |
                        ctx,
                        req: ::buffa::view::OwnedView<
                            crate::proto::sandbox::chat::v1::__buffa::view::ListDmsRequestView<
                                'static,
                            >,
                        >,
                        format|
                    {
                        let svc = ::std::sync::Arc::clone(&svc);
                        async move {
                            let sreq = ::connectrpc::ServiceRequest::<
                                crate::proto::sandbox::chat::v1::ListDmsRequest,
                            >::from_parts(req.reborrow(), req.bytes());
                            svc.list_dms(ctx, sreq)
                                .await?
                                .encode::<
                                    crate::proto::sandbox::chat::v1::ListDmsResponse,
                                >(format)
                        }
                    })
                },
            )
            .with_spec(CHAT_LIST_DMS_SPEC)
            .route_view(
                CHAT_SERVICE_NAME,
                "OpenDm",
                {
                    let svc = ::std::sync::Arc::clone(&self);
                    ::connectrpc::view_handler_fn(move |
                        ctx,
                        req: ::buffa::view::OwnedView<
                            crate::proto::sandbox::chat::v1::__buffa::view::OpenDmRequestView<
                                'static,
                            >,
                        >,
                        format|
                    {
                        let svc = ::std::sync::Arc::clone(&svc);
                        async move {
                            let sreq = ::connectrpc::ServiceRequest::<
                                crate::proto::sandbox::chat::v1::OpenDmRequest,
                            >::from_parts(req.reborrow(), req.bytes());
                            svc.open_dm(ctx, sreq)
                                .await?
                                .encode::<
                                    crate::proto::sandbox::chat::v1::OpenDmResponse,
                                >(format)
                        }
                    })
                },
            )
            .with_spec(CHAT_OPEN_DM_SPEC)
            .route_view(
                CHAT_SERVICE_NAME,
                "AuthorizeTopic",
                {
                    let svc = ::std::sync::Arc::clone(&self);
                    ::connectrpc::view_handler_fn(move |
                        ctx,
                        req: ::buffa::view::OwnedView<
                            crate::proto::sandbox::chat::v1::__buffa::view::AuthorizeTopicRequestView<
                                'static,
                            >,
                        >,
                        format|
                    {
                        let svc = ::std::sync::Arc::clone(&svc);
                        async move {
                            let sreq = ::connectrpc::ServiceRequest::<
                                crate::proto::sandbox::chat::v1::AuthorizeTopicRequest,
                            >::from_parts(req.reborrow(), req.bytes());
                            svc.authorize_topic(ctx, sreq)
                                .await?
                                .encode::<
                                    crate::proto::sandbox::chat::v1::AuthorizeTopicResponse,
                                >(format)
                        }
                    })
                },
            )
            .with_spec(CHAT_AUTHORIZE_TOPIC_SPEC)
            .route_view(
                CHAT_SERVICE_NAME,
                "ListMessages",
                {
                    let svc = ::std::sync::Arc::clone(&self);
                    ::connectrpc::view_handler_fn(move |
                        ctx,
                        req: ::buffa::view::OwnedView<
                            crate::proto::sandbox::chat::v1::__buffa::view::ListMessagesRequestView<
                                'static,
                            >,
                        >,
                        format|
                    {
                        let svc = ::std::sync::Arc::clone(&svc);
                        async move {
                            let sreq = ::connectrpc::ServiceRequest::<
                                crate::proto::sandbox::chat::v1::ListMessagesRequest,
                            >::from_parts(req.reborrow(), req.bytes());
                            svc.list_messages(ctx, sreq)
                                .await?
                                .encode::<
                                    crate::proto::sandbox::chat::v1::ListMessagesResponse,
                                >(format)
                        }
                    })
                },
            )
            .with_spec(CHAT_LIST_MESSAGES_SPEC)
            .route_view(
                CHAT_SERVICE_NAME,
                "SendMessage",
                {
                    let svc = ::std::sync::Arc::clone(&self);
                    ::connectrpc::view_handler_fn(move |
                        ctx,
                        req: ::buffa::view::OwnedView<
                            crate::proto::sandbox::chat::v1::__buffa::view::SendMessageRequestView<
                                'static,
                            >,
                        >,
                        format|
                    {
                        let svc = ::std::sync::Arc::clone(&svc);
                        async move {
                            let sreq = ::connectrpc::ServiceRequest::<
                                crate::proto::sandbox::chat::v1::SendMessageRequest,
                            >::from_parts(req.reborrow(), req.bytes());
                            svc.send_message(ctx, sreq)
                                .await?
                                .encode::<
                                    crate::proto::sandbox::chat::v1::SendMessageResponse,
                                >(format)
                        }
                    })
                },
            )
            .with_spec(CHAT_SEND_MESSAGE_SPEC)
            .route_view(
                CHAT_SERVICE_NAME,
                "GetProfile",
                {
                    let svc = ::std::sync::Arc::clone(&self);
                    ::connectrpc::view_handler_fn(move |
                        ctx,
                        req: ::buffa::view::OwnedView<
                            crate::proto::sandbox::chat::v1::__buffa::view::GetProfileRequestView<
                                'static,
                            >,
                        >,
                        format|
                    {
                        let svc = ::std::sync::Arc::clone(&svc);
                        async move {
                            let sreq = ::connectrpc::ServiceRequest::<
                                crate::proto::sandbox::chat::v1::GetProfileRequest,
                            >::from_parts(req.reborrow(), req.bytes());
                            svc.get_profile(ctx, sreq)
                                .await?
                                .encode::<
                                    crate::proto::sandbox::chat::v1::GetProfileResponse,
                                >(format)
                        }
                    })
                },
            )
            .with_spec(CHAT_GET_PROFILE_SPEC)
            .route_view(
                CHAT_SERVICE_NAME,
                "SetNickname",
                {
                    let svc = ::std::sync::Arc::clone(&self);
                    ::connectrpc::view_handler_fn(move |
                        ctx,
                        req: ::buffa::view::OwnedView<
                            crate::proto::sandbox::chat::v1::__buffa::view::SetNicknameRequestView<
                                'static,
                            >,
                        >,
                        format|
                    {
                        let svc = ::std::sync::Arc::clone(&svc);
                        async move {
                            let sreq = ::connectrpc::ServiceRequest::<
                                crate::proto::sandbox::chat::v1::SetNicknameRequest,
                            >::from_parts(req.reborrow(), req.bytes());
                            svc.set_nickname(ctx, sreq)
                                .await?
                                .encode::<
                                    crate::proto::sandbox::chat::v1::SetNicknameResponse,
                                >(format)
                        }
                    })
                },
            )
            .with_spec(CHAT_SET_NICKNAME_SPEC)
            .route_view(
                CHAT_SERVICE_NAME,
                "GetProfiles",
                {
                    let svc = ::std::sync::Arc::clone(&self);
                    ::connectrpc::view_handler_fn(move |
                        ctx,
                        req: ::buffa::view::OwnedView<
                            crate::proto::sandbox::chat::v1::__buffa::view::GetProfilesRequestView<
                                'static,
                            >,
                        >,
                        format|
                    {
                        let svc = ::std::sync::Arc::clone(&svc);
                        async move {
                            let sreq = ::connectrpc::ServiceRequest::<
                                crate::proto::sandbox::chat::v1::GetProfilesRequest,
                            >::from_parts(req.reborrow(), req.bytes());
                            svc.get_profiles(ctx, sreq)
                                .await?
                                .encode::<
                                    crate::proto::sandbox::chat::v1::GetProfilesResponse,
                                >(format)
                        }
                    })
                },
            )
            .with_spec(CHAT_GET_PROFILES_SPEC)
    }
}
/// Type-inference marker used by [`Router::add_service`](::connectrpc::Router::add_service).
#[doc(hidden)]
pub struct ChatRegisterMarker;
impl<S: Chat> ::connectrpc::ServiceRegister<ChatRegisterMarker> for ::std::sync::Arc<S> {
    fn register_service(self, router: ::connectrpc::Router) -> ::connectrpc::Router {
        <S as ChatExt>::register(self, router)
    }
}
/// Monomorphic dispatcher for `Chat`.
///
/// Unlike `.register(Router)` which type-erases each method into an `Arc<dyn ErasedHandler>` stored in a `HashMap`, this struct dispatches via a compile-time `match` on method name: no vtable, no hash lookup.
///
/// # Example
///
/// ```rust,ignore
/// use connectrpc::ConnectRpcService;
///
/// let server = ChatServer::new(MyImpl);
/// let service = ConnectRpcService::new(server);
/// // hand `service` to axum/hyper as a fallback_service
/// ```
pub struct ChatServer<T> {
    inner: ::std::sync::Arc<T>,
}
impl<T: Chat> ChatServer<T> {
    /// Wrap a service implementation in a monomorphic dispatcher.
    pub fn new(service: T) -> Self {
        Self {
            inner: ::std::sync::Arc::new(service),
        }
    }
    /// Wrap an already-`Arc`'d service implementation.
    pub fn from_arc(inner: ::std::sync::Arc<T>) -> Self {
        Self { inner }
    }
}
impl<T> Clone for ChatServer<T> {
    fn clone(&self) -> Self {
        Self {
            inner: ::std::sync::Arc::clone(&self.inner),
        }
    }
}
impl<T: Chat> ::connectrpc::Dispatcher for ChatServer<T> {
    #[inline]
    fn lookup(
        &self,
        path: &str,
    ) -> Option<::connectrpc::dispatcher::codegen::MethodDescriptor> {
        let method = path.strip_prefix("sandbox.chat.v1.Chat/")?;
        match method {
            "ListRooms" => {
                Some(
                    ::connectrpc::dispatcher::codegen::MethodDescriptor::unary(false)
                        .with_spec(CHAT_LIST_ROOMS_SPEC),
                )
            }
            "CreateRoom" => {
                Some(
                    ::connectrpc::dispatcher::codegen::MethodDescriptor::unary(false)
                        .with_spec(CHAT_CREATE_ROOM_SPEC),
                )
            }
            "ListDms" => {
                Some(
                    ::connectrpc::dispatcher::codegen::MethodDescriptor::unary(false)
                        .with_spec(CHAT_LIST_DMS_SPEC),
                )
            }
            "OpenDm" => {
                Some(
                    ::connectrpc::dispatcher::codegen::MethodDescriptor::unary(false)
                        .with_spec(CHAT_OPEN_DM_SPEC),
                )
            }
            "AuthorizeTopic" => {
                Some(
                    ::connectrpc::dispatcher::codegen::MethodDescriptor::unary(false)
                        .with_spec(CHAT_AUTHORIZE_TOPIC_SPEC),
                )
            }
            "ListMessages" => {
                Some(
                    ::connectrpc::dispatcher::codegen::MethodDescriptor::unary(false)
                        .with_spec(CHAT_LIST_MESSAGES_SPEC),
                )
            }
            "SendMessage" => {
                Some(
                    ::connectrpc::dispatcher::codegen::MethodDescriptor::unary(false)
                        .with_spec(CHAT_SEND_MESSAGE_SPEC),
                )
            }
            "GetProfile" => {
                Some(
                    ::connectrpc::dispatcher::codegen::MethodDescriptor::unary(false)
                        .with_spec(CHAT_GET_PROFILE_SPEC),
                )
            }
            "SetNickname" => {
                Some(
                    ::connectrpc::dispatcher::codegen::MethodDescriptor::unary(false)
                        .with_spec(CHAT_SET_NICKNAME_SPEC),
                )
            }
            "GetProfiles" => {
                Some(
                    ::connectrpc::dispatcher::codegen::MethodDescriptor::unary(false)
                        .with_spec(CHAT_GET_PROFILES_SPEC),
                )
            }
            _ => None,
        }
    }
    fn call_unary(
        &self,
        path: &str,
        ctx: ::connectrpc::RequestContext,
        request: ::connectrpc::Payload,
        format: ::connectrpc::CodecFormat,
    ) -> ::connectrpc::dispatcher::codegen::UnaryResult {
        let Some(method) = path.strip_prefix("sandbox.chat.v1.Chat/") else {
            return ::connectrpc::dispatcher::codegen::unimplemented_unary(path);
        };
        let _ = (&ctx, &request, &format);
        match method {
            "ListRooms" => {
                let svc = ::std::sync::Arc::clone(&self.inner);
                Box::pin(async move {
                    let body = ::connectrpc::dispatcher::codegen::request_proto_bytes::<
                        crate::proto::sandbox::chat::v1::ListRoomsRequest,
                    >(request.encoded()?, format)?;
                    let req: crate::proto::sandbox::chat::v1::__buffa::view::ListRoomsRequestView<
                        '_,
                    > = ::connectrpc::dispatcher::codegen::decode_borrowed_request_view(
                        &body,
                        ctx.decode_options(),
                    )?;
                    let req = ::connectrpc::ServiceRequest::<
                        crate::proto::sandbox::chat::v1::ListRoomsRequest,
                    >::from_parts(&req, &body);
                    svc.list_rooms(ctx, req)
                        .await?
                        .encode::<
                            crate::proto::sandbox::chat::v1::ListRoomsResponse,
                        >(format)
                })
            }
            "CreateRoom" => {
                let svc = ::std::sync::Arc::clone(&self.inner);
                Box::pin(async move {
                    let body = ::connectrpc::dispatcher::codegen::request_proto_bytes::<
                        crate::proto::sandbox::chat::v1::CreateRoomRequest,
                    >(request.encoded()?, format)?;
                    let req: crate::proto::sandbox::chat::v1::__buffa::view::CreateRoomRequestView<
                        '_,
                    > = ::connectrpc::dispatcher::codegen::decode_borrowed_request_view(
                        &body,
                        ctx.decode_options(),
                    )?;
                    let req = ::connectrpc::ServiceRequest::<
                        crate::proto::sandbox::chat::v1::CreateRoomRequest,
                    >::from_parts(&req, &body);
                    svc.create_room(ctx, req)
                        .await?
                        .encode::<
                            crate::proto::sandbox::chat::v1::CreateRoomResponse,
                        >(format)
                })
            }
            "ListDms" => {
                let svc = ::std::sync::Arc::clone(&self.inner);
                Box::pin(async move {
                    let body = ::connectrpc::dispatcher::codegen::request_proto_bytes::<
                        crate::proto::sandbox::chat::v1::ListDmsRequest,
                    >(request.encoded()?, format)?;
                    let req: crate::proto::sandbox::chat::v1::__buffa::view::ListDmsRequestView<
                        '_,
                    > = ::connectrpc::dispatcher::codegen::decode_borrowed_request_view(
                        &body,
                        ctx.decode_options(),
                    )?;
                    let req = ::connectrpc::ServiceRequest::<
                        crate::proto::sandbox::chat::v1::ListDmsRequest,
                    >::from_parts(&req, &body);
                    svc.list_dms(ctx, req)
                        .await?
                        .encode::<
                            crate::proto::sandbox::chat::v1::ListDmsResponse,
                        >(format)
                })
            }
            "OpenDm" => {
                let svc = ::std::sync::Arc::clone(&self.inner);
                Box::pin(async move {
                    let body = ::connectrpc::dispatcher::codegen::request_proto_bytes::<
                        crate::proto::sandbox::chat::v1::OpenDmRequest,
                    >(request.encoded()?, format)?;
                    let req: crate::proto::sandbox::chat::v1::__buffa::view::OpenDmRequestView<
                        '_,
                    > = ::connectrpc::dispatcher::codegen::decode_borrowed_request_view(
                        &body,
                        ctx.decode_options(),
                    )?;
                    let req = ::connectrpc::ServiceRequest::<
                        crate::proto::sandbox::chat::v1::OpenDmRequest,
                    >::from_parts(&req, &body);
                    svc.open_dm(ctx, req)
                        .await?
                        .encode::<
                            crate::proto::sandbox::chat::v1::OpenDmResponse,
                        >(format)
                })
            }
            "AuthorizeTopic" => {
                let svc = ::std::sync::Arc::clone(&self.inner);
                Box::pin(async move {
                    let body = ::connectrpc::dispatcher::codegen::request_proto_bytes::<
                        crate::proto::sandbox::chat::v1::AuthorizeTopicRequest,
                    >(request.encoded()?, format)?;
                    let req: crate::proto::sandbox::chat::v1::__buffa::view::AuthorizeTopicRequestView<
                        '_,
                    > = ::connectrpc::dispatcher::codegen::decode_borrowed_request_view(
                        &body,
                        ctx.decode_options(),
                    )?;
                    let req = ::connectrpc::ServiceRequest::<
                        crate::proto::sandbox::chat::v1::AuthorizeTopicRequest,
                    >::from_parts(&req, &body);
                    svc.authorize_topic(ctx, req)
                        .await?
                        .encode::<
                            crate::proto::sandbox::chat::v1::AuthorizeTopicResponse,
                        >(format)
                })
            }
            "ListMessages" => {
                let svc = ::std::sync::Arc::clone(&self.inner);
                Box::pin(async move {
                    let body = ::connectrpc::dispatcher::codegen::request_proto_bytes::<
                        crate::proto::sandbox::chat::v1::ListMessagesRequest,
                    >(request.encoded()?, format)?;
                    let req: crate::proto::sandbox::chat::v1::__buffa::view::ListMessagesRequestView<
                        '_,
                    > = ::connectrpc::dispatcher::codegen::decode_borrowed_request_view(
                        &body,
                        ctx.decode_options(),
                    )?;
                    let req = ::connectrpc::ServiceRequest::<
                        crate::proto::sandbox::chat::v1::ListMessagesRequest,
                    >::from_parts(&req, &body);
                    svc.list_messages(ctx, req)
                        .await?
                        .encode::<
                            crate::proto::sandbox::chat::v1::ListMessagesResponse,
                        >(format)
                })
            }
            "SendMessage" => {
                let svc = ::std::sync::Arc::clone(&self.inner);
                Box::pin(async move {
                    let body = ::connectrpc::dispatcher::codegen::request_proto_bytes::<
                        crate::proto::sandbox::chat::v1::SendMessageRequest,
                    >(request.encoded()?, format)?;
                    let req: crate::proto::sandbox::chat::v1::__buffa::view::SendMessageRequestView<
                        '_,
                    > = ::connectrpc::dispatcher::codegen::decode_borrowed_request_view(
                        &body,
                        ctx.decode_options(),
                    )?;
                    let req = ::connectrpc::ServiceRequest::<
                        crate::proto::sandbox::chat::v1::SendMessageRequest,
                    >::from_parts(&req, &body);
                    svc.send_message(ctx, req)
                        .await?
                        .encode::<
                            crate::proto::sandbox::chat::v1::SendMessageResponse,
                        >(format)
                })
            }
            "GetProfile" => {
                let svc = ::std::sync::Arc::clone(&self.inner);
                Box::pin(async move {
                    let body = ::connectrpc::dispatcher::codegen::request_proto_bytes::<
                        crate::proto::sandbox::chat::v1::GetProfileRequest,
                    >(request.encoded()?, format)?;
                    let req: crate::proto::sandbox::chat::v1::__buffa::view::GetProfileRequestView<
                        '_,
                    > = ::connectrpc::dispatcher::codegen::decode_borrowed_request_view(
                        &body,
                        ctx.decode_options(),
                    )?;
                    let req = ::connectrpc::ServiceRequest::<
                        crate::proto::sandbox::chat::v1::GetProfileRequest,
                    >::from_parts(&req, &body);
                    svc.get_profile(ctx, req)
                        .await?
                        .encode::<
                            crate::proto::sandbox::chat::v1::GetProfileResponse,
                        >(format)
                })
            }
            "SetNickname" => {
                let svc = ::std::sync::Arc::clone(&self.inner);
                Box::pin(async move {
                    let body = ::connectrpc::dispatcher::codegen::request_proto_bytes::<
                        crate::proto::sandbox::chat::v1::SetNicknameRequest,
                    >(request.encoded()?, format)?;
                    let req: crate::proto::sandbox::chat::v1::__buffa::view::SetNicknameRequestView<
                        '_,
                    > = ::connectrpc::dispatcher::codegen::decode_borrowed_request_view(
                        &body,
                        ctx.decode_options(),
                    )?;
                    let req = ::connectrpc::ServiceRequest::<
                        crate::proto::sandbox::chat::v1::SetNicknameRequest,
                    >::from_parts(&req, &body);
                    svc.set_nickname(ctx, req)
                        .await?
                        .encode::<
                            crate::proto::sandbox::chat::v1::SetNicknameResponse,
                        >(format)
                })
            }
            "GetProfiles" => {
                let svc = ::std::sync::Arc::clone(&self.inner);
                Box::pin(async move {
                    let body = ::connectrpc::dispatcher::codegen::request_proto_bytes::<
                        crate::proto::sandbox::chat::v1::GetProfilesRequest,
                    >(request.encoded()?, format)?;
                    let req: crate::proto::sandbox::chat::v1::__buffa::view::GetProfilesRequestView<
                        '_,
                    > = ::connectrpc::dispatcher::codegen::decode_borrowed_request_view(
                        &body,
                        ctx.decode_options(),
                    )?;
                    let req = ::connectrpc::ServiceRequest::<
                        crate::proto::sandbox::chat::v1::GetProfilesRequest,
                    >::from_parts(&req, &body);
                    svc.get_profiles(ctx, req)
                        .await?
                        .encode::<
                            crate::proto::sandbox::chat::v1::GetProfilesResponse,
                        >(format)
                })
            }
            _ => ::connectrpc::dispatcher::codegen::unimplemented_unary(path),
        }
    }
    fn call_server_streaming(
        &self,
        path: &str,
        ctx: ::connectrpc::RequestContext,
        request: ::buffa::bytes::Bytes,
        format: ::connectrpc::CodecFormat,
    ) -> ::connectrpc::dispatcher::codegen::StreamingResult {
        let Some(method) = path.strip_prefix("sandbox.chat.v1.Chat/") else {
            return ::connectrpc::dispatcher::codegen::unimplemented_streaming(path);
        };
        let _ = (&ctx, &request, &format);
        match method {
            _ => ::connectrpc::dispatcher::codegen::unimplemented_streaming(path),
        }
    }
    fn call_client_streaming(
        &self,
        path: &str,
        ctx: ::connectrpc::RequestContext,
        requests: ::connectrpc::dispatcher::codegen::RequestStream,
        format: ::connectrpc::CodecFormat,
    ) -> ::connectrpc::dispatcher::codegen::UnaryResult {
        let Some(method) = path.strip_prefix("sandbox.chat.v1.Chat/") else {
            return ::connectrpc::dispatcher::codegen::unimplemented_unary(path);
        };
        let _ = (&ctx, &requests, &format);
        match method {
            _ => ::connectrpc::dispatcher::codegen::unimplemented_unary(path),
        }
    }
    fn call_bidi_streaming(
        &self,
        path: &str,
        ctx: ::connectrpc::RequestContext,
        requests: ::connectrpc::dispatcher::codegen::RequestStream,
        format: ::connectrpc::CodecFormat,
    ) -> ::connectrpc::dispatcher::codegen::StreamingResult {
        let Some(method) = path.strip_prefix("sandbox.chat.v1.Chat/") else {
            return ::connectrpc::dispatcher::codegen::unimplemented_streaming(path);
        };
        let _ = (&ctx, &requests, &format);
        match method {
            _ => ::connectrpc::dispatcher::codegen::unimplemented_streaming(path),
        }
    }
}
/// Client for this service.
///
/// Generic over `T: ClientTransport`. For **gRPC** (HTTP/2), use
/// `Http2Connection` — it has honest `poll_ready` and composes with
/// `tower::balance` for multi-connection load balancing. For **Connect
/// over HTTP/1.1** (or unknown protocol), use `HttpClient`.
///
/// # Example (gRPC / HTTP/2)
///
/// ```rust,ignore
/// use connectrpc::client::{Http2Connection, ClientConfig};
/// use connectrpc::Protocol;
///
/// let uri: http::Uri = "http://localhost:8080".parse()?;
/// let conn = Http2Connection::connect_plaintext(uri.clone()).await?.shared(1024);
/// let config = ClientConfig::new(uri).with_protocol(Protocol::Grpc);
///
/// let client = ChatClient::new(conn, config);
/// let response = client.list_rooms(request).await?;
/// ```
///
/// # Example (Connect / HTTP/1.1 or ALPN)
///
/// ```rust,ignore
/// use connectrpc::client::{HttpClient, ClientConfig};
///
/// let http = HttpClient::plaintext();  // cleartext http:// only
/// let config = ClientConfig::new("http://localhost:8080".parse()?);
///
/// let client = ChatClient::new(http, config);
/// let response = client.list_rooms(request).await?;
/// ```
///
/// # Working with the response
///
/// Unary calls return [`UnaryResponse<OwnedView<FooView>>`](::connectrpc::client::UnaryResponse).
/// [`view()`](::connectrpc::client::UnaryResponse::view) borrows the response
/// message, so field access is zero-copy:
///
/// ```rust,ignore
/// let resp = client.list_rooms(request).await?;
/// let name: &str = resp.view().name;  // borrow into the response buffer
/// ```
///
/// If you need the owned struct (e.g. to store or pass by value), use
/// [`into_owned()`](::connectrpc::client::UnaryResponse::into_owned):
///
/// ```rust,ignore
/// let owned = client.list_rooms(request).await?.into_owned();
/// ```
///
/// [`into_view()`](::connectrpc::client::UnaryResponse::into_view) keeps the
/// zero-copy decoded body (an `OwnedView`) without copying; field access on it
/// goes through `.reborrow()`. Streaming responses yield one
/// [`StreamMessage`](::connectrpc::StreamMessage) per received message from
/// `.message().await` — read fields zero-copy through the generated accessor
/// methods (`msg.name()`) or `.view()`, or convert with `.to_owned_message()`.
#[derive(Clone)]
pub struct ChatClient<T> {
    transport: T,
    config: ::connectrpc::client::ClientConfig,
}
impl<T> ChatClient<T>
where
    T: ::connectrpc::client::ClientTransport,
    <T::ResponseBody as ::connectrpc::http_body::Body>::Error: ::std::fmt::Display,
{
    /// Create a new client with the given transport and configuration.
    pub fn new(transport: T, config: ::connectrpc::client::ClientConfig) -> Self {
        Self { transport, config }
    }
    /// Get the client configuration.
    pub fn config(&self) -> &::connectrpc::client::ClientConfig {
        &self.config
    }
    /// Get a mutable reference to the client configuration.
    pub fn config_mut(&mut self) -> &mut ::connectrpc::client::ClientConfig {
        &mut self.config
    }
    /// Call the ListRooms RPC. Sends a request to /sandbox.chat.v1.Chat/ListRooms.
    pub async fn list_rooms(
        &self,
        request: crate::proto::sandbox::chat::v1::ListRoomsRequest,
    ) -> Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::proto::sandbox::chat::v1::__buffa::view::ListRoomsResponseView<
                    'static,
                >,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        self.list_rooms_with_options(
                request,
                ::connectrpc::client::CallOptions::default(),
            )
            .await
    }
    /// Call the ListRooms RPC with explicit per-call options. Options override [`ClientConfig`](::connectrpc::client::ClientConfig) defaults.
    pub async fn list_rooms_with_options(
        &self,
        request: crate::proto::sandbox::chat::v1::ListRoomsRequest,
        options: ::connectrpc::client::CallOptions,
    ) -> Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::proto::sandbox::chat::v1::__buffa::view::ListRoomsResponseView<
                    'static,
                >,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        ::connectrpc::client::call_unary(
                &self.transport,
                &self.config,
                CHAT_LIST_ROOMS_SPEC.with_origin(::connectrpc::SpecOrigin::Client),
                request,
                options,
            )
            .await
    }
    /// Call the CreateRoom RPC. Sends a request to /sandbox.chat.v1.Chat/CreateRoom.
    pub async fn create_room(
        &self,
        request: crate::proto::sandbox::chat::v1::CreateRoomRequest,
    ) -> Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::proto::sandbox::chat::v1::__buffa::view::CreateRoomResponseView<
                    'static,
                >,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        self.create_room_with_options(
                request,
                ::connectrpc::client::CallOptions::default(),
            )
            .await
    }
    /// Call the CreateRoom RPC with explicit per-call options. Options override [`ClientConfig`](::connectrpc::client::ClientConfig) defaults.
    pub async fn create_room_with_options(
        &self,
        request: crate::proto::sandbox::chat::v1::CreateRoomRequest,
        options: ::connectrpc::client::CallOptions,
    ) -> Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::proto::sandbox::chat::v1::__buffa::view::CreateRoomResponseView<
                    'static,
                >,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        ::connectrpc::client::call_unary(
                &self.transport,
                &self.config,
                CHAT_CREATE_ROOM_SPEC.with_origin(::connectrpc::SpecOrigin::Client),
                request,
                options,
            )
            .await
    }
    /// Call the ListDms RPC. Sends a request to /sandbox.chat.v1.Chat/ListDms.
    pub async fn list_dms(
        &self,
        request: crate::proto::sandbox::chat::v1::ListDmsRequest,
    ) -> Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::proto::sandbox::chat::v1::__buffa::view::ListDmsResponseView<
                    'static,
                >,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        self.list_dms_with_options(request, ::connectrpc::client::CallOptions::default())
            .await
    }
    /// Call the ListDms RPC with explicit per-call options. Options override [`ClientConfig`](::connectrpc::client::ClientConfig) defaults.
    pub async fn list_dms_with_options(
        &self,
        request: crate::proto::sandbox::chat::v1::ListDmsRequest,
        options: ::connectrpc::client::CallOptions,
    ) -> Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::proto::sandbox::chat::v1::__buffa::view::ListDmsResponseView<
                    'static,
                >,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        ::connectrpc::client::call_unary(
                &self.transport,
                &self.config,
                CHAT_LIST_DMS_SPEC.with_origin(::connectrpc::SpecOrigin::Client),
                request,
                options,
            )
            .await
    }
    /// Call the OpenDm RPC. Sends a request to /sandbox.chat.v1.Chat/OpenDm.
    pub async fn open_dm(
        &self,
        request: crate::proto::sandbox::chat::v1::OpenDmRequest,
    ) -> Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::proto::sandbox::chat::v1::__buffa::view::OpenDmResponseView<
                    'static,
                >,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        self.open_dm_with_options(request, ::connectrpc::client::CallOptions::default())
            .await
    }
    /// Call the OpenDm RPC with explicit per-call options. Options override [`ClientConfig`](::connectrpc::client::ClientConfig) defaults.
    pub async fn open_dm_with_options(
        &self,
        request: crate::proto::sandbox::chat::v1::OpenDmRequest,
        options: ::connectrpc::client::CallOptions,
    ) -> Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::proto::sandbox::chat::v1::__buffa::view::OpenDmResponseView<
                    'static,
                >,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        ::connectrpc::client::call_unary(
                &self.transport,
                &self.config,
                CHAT_OPEN_DM_SPEC.with_origin(::connectrpc::SpecOrigin::Client),
                request,
                options,
            )
            .await
    }
    /// Call the AuthorizeTopic RPC. Sends a request to /sandbox.chat.v1.Chat/AuthorizeTopic.
    pub async fn authorize_topic(
        &self,
        request: crate::proto::sandbox::chat::v1::AuthorizeTopicRequest,
    ) -> Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::proto::sandbox::chat::v1::__buffa::view::AuthorizeTopicResponseView<
                    'static,
                >,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        self.authorize_topic_with_options(
                request,
                ::connectrpc::client::CallOptions::default(),
            )
            .await
    }
    /// Call the AuthorizeTopic RPC with explicit per-call options. Options override [`ClientConfig`](::connectrpc::client::ClientConfig) defaults.
    pub async fn authorize_topic_with_options(
        &self,
        request: crate::proto::sandbox::chat::v1::AuthorizeTopicRequest,
        options: ::connectrpc::client::CallOptions,
    ) -> Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::proto::sandbox::chat::v1::__buffa::view::AuthorizeTopicResponseView<
                    'static,
                >,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        ::connectrpc::client::call_unary(
                &self.transport,
                &self.config,
                CHAT_AUTHORIZE_TOPIC_SPEC.with_origin(::connectrpc::SpecOrigin::Client),
                request,
                options,
            )
            .await
    }
    /// Call the ListMessages RPC. Sends a request to /sandbox.chat.v1.Chat/ListMessages.
    pub async fn list_messages(
        &self,
        request: crate::proto::sandbox::chat::v1::ListMessagesRequest,
    ) -> Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::proto::sandbox::chat::v1::__buffa::view::ListMessagesResponseView<
                    'static,
                >,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        self.list_messages_with_options(
                request,
                ::connectrpc::client::CallOptions::default(),
            )
            .await
    }
    /// Call the ListMessages RPC with explicit per-call options. Options override [`ClientConfig`](::connectrpc::client::ClientConfig) defaults.
    pub async fn list_messages_with_options(
        &self,
        request: crate::proto::sandbox::chat::v1::ListMessagesRequest,
        options: ::connectrpc::client::CallOptions,
    ) -> Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::proto::sandbox::chat::v1::__buffa::view::ListMessagesResponseView<
                    'static,
                >,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        ::connectrpc::client::call_unary(
                &self.transport,
                &self.config,
                CHAT_LIST_MESSAGES_SPEC.with_origin(::connectrpc::SpecOrigin::Client),
                request,
                options,
            )
            .await
    }
    /// Call the SendMessage RPC. Sends a request to /sandbox.chat.v1.Chat/SendMessage.
    pub async fn send_message(
        &self,
        request: crate::proto::sandbox::chat::v1::SendMessageRequest,
    ) -> Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::proto::sandbox::chat::v1::__buffa::view::SendMessageResponseView<
                    'static,
                >,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        self.send_message_with_options(
                request,
                ::connectrpc::client::CallOptions::default(),
            )
            .await
    }
    /// Call the SendMessage RPC with explicit per-call options. Options override [`ClientConfig`](::connectrpc::client::ClientConfig) defaults.
    pub async fn send_message_with_options(
        &self,
        request: crate::proto::sandbox::chat::v1::SendMessageRequest,
        options: ::connectrpc::client::CallOptions,
    ) -> Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::proto::sandbox::chat::v1::__buffa::view::SendMessageResponseView<
                    'static,
                >,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        ::connectrpc::client::call_unary(
                &self.transport,
                &self.config,
                CHAT_SEND_MESSAGE_SPEC.with_origin(::connectrpc::SpecOrigin::Client),
                request,
                options,
            )
            .await
    }
    /// Call the GetProfile RPC. Sends a request to /sandbox.chat.v1.Chat/GetProfile.
    pub async fn get_profile(
        &self,
        request: crate::proto::sandbox::chat::v1::GetProfileRequest,
    ) -> Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::proto::sandbox::chat::v1::__buffa::view::GetProfileResponseView<
                    'static,
                >,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        self.get_profile_with_options(
                request,
                ::connectrpc::client::CallOptions::default(),
            )
            .await
    }
    /// Call the GetProfile RPC with explicit per-call options. Options override [`ClientConfig`](::connectrpc::client::ClientConfig) defaults.
    pub async fn get_profile_with_options(
        &self,
        request: crate::proto::sandbox::chat::v1::GetProfileRequest,
        options: ::connectrpc::client::CallOptions,
    ) -> Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::proto::sandbox::chat::v1::__buffa::view::GetProfileResponseView<
                    'static,
                >,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        ::connectrpc::client::call_unary(
                &self.transport,
                &self.config,
                CHAT_GET_PROFILE_SPEC.with_origin(::connectrpc::SpecOrigin::Client),
                request,
                options,
            )
            .await
    }
    /// Call the SetNickname RPC. Sends a request to /sandbox.chat.v1.Chat/SetNickname.
    pub async fn set_nickname(
        &self,
        request: crate::proto::sandbox::chat::v1::SetNicknameRequest,
    ) -> Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::proto::sandbox::chat::v1::__buffa::view::SetNicknameResponseView<
                    'static,
                >,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        self.set_nickname_with_options(
                request,
                ::connectrpc::client::CallOptions::default(),
            )
            .await
    }
    /// Call the SetNickname RPC with explicit per-call options. Options override [`ClientConfig`](::connectrpc::client::ClientConfig) defaults.
    pub async fn set_nickname_with_options(
        &self,
        request: crate::proto::sandbox::chat::v1::SetNicknameRequest,
        options: ::connectrpc::client::CallOptions,
    ) -> Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::proto::sandbox::chat::v1::__buffa::view::SetNicknameResponseView<
                    'static,
                >,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        ::connectrpc::client::call_unary(
                &self.transport,
                &self.config,
                CHAT_SET_NICKNAME_SPEC.with_origin(::connectrpc::SpecOrigin::Client),
                request,
                options,
            )
            .await
    }
    /// Call the GetProfiles RPC. Sends a request to /sandbox.chat.v1.Chat/GetProfiles.
    pub async fn get_profiles(
        &self,
        request: crate::proto::sandbox::chat::v1::GetProfilesRequest,
    ) -> Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::proto::sandbox::chat::v1::__buffa::view::GetProfilesResponseView<
                    'static,
                >,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        self.get_profiles_with_options(
                request,
                ::connectrpc::client::CallOptions::default(),
            )
            .await
    }
    /// Call the GetProfiles RPC with explicit per-call options. Options override [`ClientConfig`](::connectrpc::client::ClientConfig) defaults.
    pub async fn get_profiles_with_options(
        &self,
        request: crate::proto::sandbox::chat::v1::GetProfilesRequest,
        options: ::connectrpc::client::CallOptions,
    ) -> Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::proto::sandbox::chat::v1::__buffa::view::GetProfilesResponseView<
                    'static,
                >,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        ::connectrpc::client::call_unary(
                &self.transport,
                &self.config,
                CHAT_GET_PROFILES_SPEC.with_origin(::connectrpc::SpecOrigin::Client),
                request,
                options,
            )
            .await
    }
}
