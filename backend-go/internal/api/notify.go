package api

import (
	"context"

	"connectrpc.com/connect"

	notifyv1 "dim/app-sandbox-backend/gen/sandbox/notify/v1"
)

// NotifyHandler is the thin Connect adapter over the notify module.
type NotifyHandler struct {
	module NotifyService
}

// NewNotifyHandler returns a Connect handler for sandbox.notify.v1.Notify.
func NewNotifyHandler(module NotifyService) *NotifyHandler {
	return &NotifyHandler{module: module}
}

// SendToast pushes a toast to the caller. The user comes from the verified token, never from the request.
func (h *NotifyHandler) SendToast(ctx context.Context, _ *connect.Request[notifyv1.SendToastRequest]) (*connect.Response[notifyv1.SendToastResponse], error) {
	userID, err := principalFrom(ctx)
	if err != nil {
		return nil, err
	}
	delivered, err := h.module.SendToast(ctx, userID)
	if err != nil {
		return nil, connectError(ctx, "send toast", err, notifyRules)
	}
	return connect.NewResponse(&notifyv1.SendToastResponse{Delivered: delivered}), nil
}

// notifyRules is the error table of the notify handlers. The module has no client errors: a failure is the
// push to ws-common being unavailable.
var notifyRules = ErrorRules{
	Unknown:     connect.CodeUnavailable,
	UnknownText: "notifications are unavailable",
}
