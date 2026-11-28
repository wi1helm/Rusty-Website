#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
source "$SCRIPT_DIR/common.sh"

signup_account logout-session
assert_dashboard_for_cookie_jar "$COOKIE_JAR"

SESSION_ID="$(awk '$6 == "session" { value = $7 } END { print value }' "$COOKIE_JAR")"
[[ -n "$SESSION_ID" ]] || fail "Signup cookie jar did not contain a session identifier."

http_request "${TEST_ID}-logout" \
  --request POST \
  --header "Origin: $BASE_URL" \
  --cookie "$COOKIE_JAR" \
  "$BASE_URL/api/auth/logout"
assert_status 303 "$HTTP_STATUS" "Logout with an active session"
assert_header_contains "$RESPONSE_HEADERS" 'location: /login'
assert_header_contains "$RESPONSE_HEADERS" 'set-cookie: session=;'

for route in /dashboard /members; do
  route_name="${route//\//-}"
  http_request "${TEST_ID}-after-logout-${route_name}" \
    --header "Cookie: session=$SESSION_ID" \
    "$BASE_URL$route"
  assert_status 303 "$HTTP_STATUS" "Previously authenticated request to $route after logout"
  assert_header_contains "$RESPONSE_HEADERS" 'location: /login'
done

pass "Logout expires the cookie and invalidates access to protected workspace pages"