# Checks of app-sandbox in the local production check. Sourced by dim-infra/scripts/prodcheck.sh, which
# describes the helpers used here.

sandbox_call() { # sandbox_call PATH [curl arguments]
  local path="$1"
  shift
  get -H "Content-Type: application/json" -H "Connect-Protocol-Version: 1" -X POST -d '{}' "$@" "$APP_ORIGIN$path"
}

app_check() {
  local backend code auth
  for backend in go rust; do
    code="$(sandbox_call "/api/$backend/sandbox.hello.v1.Hello/Greet" -o /dev/null -w '%{http_code}')"
    if [ "$code" = 401 ]; then
      pass "$backend sandbox API refuses a request without a token"
    else
      failed "$backend sandbox API without token: $code"
    fi
  done

  auth="Authorization: Bearer $E2E_TOKEN"
  if [ "$(sandbox_call /api/go/sandbox.hello.v1.Hello/Greet -H "$auth" -o /dev/null -w '%{http_code}')" = 200 ] &&
    [ "$(sandbox_call /api/rust/sandbox.hello.v1.Hello/Greet -H "$auth" -o /dev/null -w '%{http_code}')" = 200 ]; then
    pass "both sandbox APIs accept the token"
  else
    failed "a sandbox API does not accept the token"
  fi
  if sandbox_call /api/go/sandbox.relay.v1.Relay/AskPeer -H "$auth" | jq -e '.peerMessage | contains("Rust")' >/dev/null &&
    sandbox_call /api/rust/sandbox.relay.v1.Relay/AskPeer -H "$auth" | jq -e '.peerMessage | contains("Go")' >/dev/null; then
    pass "each sandbox backend reaches the other one"
  else
    failed "relay between the sandbox backends"
  fi

  local out prefix
  for prefix in /api/go /api/rust; do
    if out="$(DIM_WS_CLIENT="$INFRA_DIR/scripts/lib/ws-client.mjs" WS_HOST="$(value WS_HOST)" APP_HOST="$APP_HOST" \
      CA_FILE="$INFRA_DIR/build/caddy-root.crt" TOKEN="$E2E_TOKEN" node "$APP_DIR/ws-toast.mjs" "$prefix" 2>&1)"; then
      pass "toast sent through $prefix arrives on the WebSocket ($out)"
    else
      failed "toast through $prefix: $out"
    fi
  done
  local mode
  for mode in subscribe-denied subscribe-public; do
    if out="$(ws_check "$mode" "$APP_ORIGIN" sandbox)"; then
      pass "$mode ($out)"
    else
      failed "WebSocket check $mode: $out"
    fi
  done

  rm -f "$INFRA_DIR/build/sandbox-rust"
  export_files "$(image sandbox-rust)" /sandbox-rust "$INFRA_DIR/build/sandbox-rust"
  check_static_binary sandbox-rust "$INFRA_DIR/build/sandbox-rust"

  if [ -n "$(find "$APP_WEB_DIR" -name '*.map')" ] || grep -rqF "sourceMappingURL" "$APP_WEB_DIR"; then
    failed "sandbox files carry source maps"
  else
    pass "sandbox files carry no source maps"
  fi
  if grep -rqF "${SSO_URL#https://}" "$APP_WEB_DIR"; then
    failed "sandbox files contain the SSO host name"
  else
    pass "sandbox files contain no host name"
  fi
  if get "$APP_ORIGIN/config.json" | jq -e --arg i "$SSO_URL" --arg w "wss://$(value WS_HOST)/ws" \
    '.ssoIssuer == $i and .wsUrl == $w' >/dev/null; then
    pass "sandbox page gets the issuer and the socket address from /config.json"
  else
    failed "sandbox /config.json does not name the issuer and the socket"
  fi
  if get "$APP_ORIGIN/callback" | grep -q '<div id="root"'; then
    pass "sandbox single-page routes return the app"
  else
    failed "sandbox /callback does not return the app"
  fi
}
