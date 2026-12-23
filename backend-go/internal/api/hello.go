package api

import (
	"context"

	"connectrpc.com/connect"

	hellov1 "dim/app-sandbox-backend/gen/sandbox/hello/v1"
)

// HelloHandler is the thin Connect adapter over the hello module.
type HelloHandler struct {
	module HelloService
}

// NewHelloHandler returns a Connect handler for sandbox.hello.v1.Hello.
func NewHelloHandler(module HelloService) *HelloHandler {
	return &HelloHandler{module: module}
}

// Greet returns the greeting from the hello module.
func (h *HelloHandler) Greet(ctx context.Context, _ *connect.Request[hellov1.GreetRequest]) (*connect.Response[hellov1.GreetResponse], error) {
	return connect.NewResponse(&hellov1.GreetResponse{Message: h.module.Greet()}), nil
}
