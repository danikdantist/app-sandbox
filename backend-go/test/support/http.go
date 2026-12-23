package support

import (
	"net/http"
	"net/http/httptest"
)

// APIBase is the address the Connect clients of the tests call. Only the path matters: the client sends
// into the handler in memory.
const APIBase = "http://sandbox.example/api"

// HandlerClient returns an HTTP client that sends every request straight into handler. It is how the tests
// reach the sandbox API without a socket, as a real Connect client would.
func HandlerClient(handler http.Handler) *http.Client {
	return &http.Client{Transport: handlerRoundTripper{handler: handler}}
}

type handlerRoundTripper struct {
	handler http.Handler
}

func (rt handlerRoundTripper) RoundTrip(req *http.Request) (*http.Response, error) {
	rec := httptest.NewRecorder()
	rt.handler.ServeHTTP(rec, req)
	resp := rec.Result()
	resp.Request = req
	return resp, nil
}
