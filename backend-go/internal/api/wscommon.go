package api

import (
	"context"

	"connectrpc.com/connect"

	wscommonv1 "dim/app-sandbox-backend/gen/sandbox/wscommon/v1"
	"dim/app-sandbox-backend/internal/modules/wscommon"
)

// WsCommonHandler is the thin Connect adapter over the wscommon module.
type WsCommonHandler struct {
	module WsCommonService
}

// NewWsCommonHandler returns a Connect handler for sandbox.wscommon.v1.WsCommon.
func NewWsCommonHandler(module WsCommonService) *WsCommonHandler {
	return &WsCommonHandler{module: module}
}

// Echo pushes an echo to the caller.
func (h *WsCommonHandler) Echo(ctx context.Context, _ *connect.Request[wscommonv1.EchoRequest]) (*connect.Response[wscommonv1.EchoResponse], error) {
	userID, err := principalFrom(ctx)
	if err != nil {
		return nil, err
	}
	delivered, err := h.module.Echo(ctx, userID)
	if err != nil {
		return nil, connectError(ctx, "wscommon echo", err, wscommonRules)
	}
	return connect.NewResponse(&wscommonv1.EchoResponse{Delivered: delivered}), nil
}

// EchoMany broadcasts an echo to the listed users on the lab page.
func (h *WsCommonHandler) EchoMany(ctx context.Context, req *connect.Request[wscommonv1.EchoManyRequest]) (*connect.Response[wscommonv1.EchoManyResponse], error) {
	if _, err := principalFrom(ctx); err != nil {
		return nil, err
	}
	delivered, err := h.module.EchoMany(ctx, req.Msg.GetUserIds())
	if err != nil {
		return nil, connectError(ctx, "wscommon echo many", err, wscommonRules)
	}
	return connect.NewResponse(&wscommonv1.EchoManyResponse{DeliveredUsers: delivered}), nil
}

// AuthorizeLab returns a ticket for presence:sandbox:wscommon:lab.
func (h *WsCommonHandler) AuthorizeLab(ctx context.Context, req *connect.Request[wscommonv1.AuthorizeLabRequest]) (*connect.Response[wscommonv1.AuthorizeLabResponse], error) {
	if _, err := principalFrom(ctx); err != nil {
		return nil, err
	}
	ticketBytes, exp, err := h.module.AuthorizeLab(req.Msg.GetSessionId())
	if err != nil {
		return nil, connectError(ctx, "wscommon authorize lab", err, wscommonRules)
	}
	return connect.NewResponse(&wscommonv1.AuthorizeLabResponse{Ticket: ticketBytes, ExpUnix: exp}), nil
}

// wscommonRules is the error table of the wscommon handlers. The module has no client errors beyond bad input;
// every other failure is ws-common or the ticket signer being unavailable.
var wscommonRules = ErrorRules{
	Mappings: []Mapping{
		{Err: wscommon.ErrBadInput, Code: connect.CodeInvalidArgument},
	},
	Unknown:     connect.CodeUnavailable,
	UnknownText: "ws-common is unavailable",
}
