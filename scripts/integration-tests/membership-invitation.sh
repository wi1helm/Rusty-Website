#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
source "$SCRIPT_DIR/common.sh"

signup_account membership-invitation

http_request "${TEST_ID}-owner-members-page" \
  --cookie "$COOKIE_JAR" \
  "$BASE_URL/members"
assert_status 200 "$HTTP_STATUS" "Owner members page"
assert_body_contains "$RESPONSE_BODY" "$TEST_EMAIL"
assert_body_contains "$RESPONSE_BODY" 'owner'
assert_body_contains "$RESPONSE_BODY" 'action="/members/invitations"'

INVITED_EMAIL="invited-${TEST_ID}@example.test"
MEMBER_PASSWORD='Invited-member-password-1'
MEMBER_COOKIE_JAR="$TEST_TMP_DIR/${TEST_ID}-member.cookies"

http_request "${TEST_ID}-create-invitation" \
  --request POST \
  --header "Origin: $BASE_URL" \
  --cookie "$COOKIE_JAR" \
  --data-urlencode "email=$INVITED_EMAIL" \
  "$BASE_URL/members/invitations"
assert_status 303 "$HTTP_STATUS" "Owner invitation creation"
assert_header_contains "$RESPONSE_HEADERS" 'location: /members?notice=created'

http_request "${TEST_ID}-pending-invitation" \
  --cookie "$COOKIE_JAR" \
  "$BASE_URL/members"
assert_status 200 "$HTTP_STATUS" "Owner pending invitation list"
assert_body_contains "$RESPONSE_BODY" "$INVITED_EMAIL"
INVITATION_CODE="$(sed -nE 's#.*<code>([0-9a-f]{32})</code>.*#\1#p' "$RESPONSE_BODY" | head -n 1)"
if [[ ! "$INVITATION_CODE" =~ ^[0-9a-f]{32}$ ]]; then
  fail "Owner members page did not render a valid invitation code."
fi
pass "Owner can retrieve the pending email-bound invitation code"

http_request "${TEST_ID}-join-page" "$BASE_URL/join"
assert_status 200 "$HTTP_STATUS" "Public organization join page"
assert_body_contains "$RESPONSE_BODY" 'action="/api/organizations/join"'

http_request "${TEST_ID}-wrong-invitation-email" \
  --request POST \
  --header "Origin: $BASE_URL" \
  --header 'Content-Type: application/json' \
  --data "{\"email\":\"wrong-${INVITED_EMAIL}\",\"password\":\"$MEMBER_PASSWORD\",\"code\":\"$INVITATION_CODE\"}" \
  "$BASE_URL/api/organizations/join"
assert_status 400 "$HTTP_STATUS" "Join attempt using an invitation with a different email"
assert_body_contains "$RESPONSE_BODY" '"code":"invalid-invitation"'

http_request "${TEST_ID}-redeem-invitation" \
  --request POST \
  --header "Origin: $BASE_URL" \
  --header 'Content-Type: application/json' \
  --cookie-jar "$MEMBER_COOKIE_JAR" \
  --data "{\"email\":\"$INVITED_EMAIL\",\"password\":\"$MEMBER_PASSWORD\",\"code\":\"$INVITATION_CODE\"}" \
  "$BASE_URL/api/organizations/join"
assert_status 201 "$HTTP_STATUS" "Join using the invited email and code"
assert_body_contains "$RESPONSE_BODY" '"redirectTo":"/dashboard"'
assert_header_contains "$RESPONSE_HEADERS" 'set-cookie: session='
[[ -s "$MEMBER_COOKIE_JAR" ]] || fail "Successful join did not store a member session cookie."
pass "Successful invitation redemption established a member session"

assert_dashboard_for_cookie_jar "$MEMBER_COOKIE_JAR"

http_request "${TEST_ID}-member-read-only-members-page" \
  --cookie "$MEMBER_COOKIE_JAR" \
  "$BASE_URL/members"
assert_status 200 "$HTTP_STATUS" "Joined member read-only members page"
assert_body_contains "$RESPONSE_BODY" "$TEST_EMAIL"
assert_body_contains "$RESPONSE_BODY" "$INVITED_EMAIL"
assert_body_contains "$RESPONSE_BODY" 'member'
if grep -Fq 'action="/members/invitations"' "$RESPONSE_BODY"; then
  fail "A regular member was shown the invitation creation form."
fi
pass "Regular member can view the member list without invitation controls"

http_request "${TEST_ID}-owner-after-join" \
  --cookie "$COOKIE_JAR" \
  "$BASE_URL/members"
assert_status 200 "$HTTP_STATUS" "Owner members page after invitation redemption"
assert_body_contains "$RESPONSE_BODY" "$INVITED_EMAIL"
if grep -Fq -- "$INVITATION_CODE" "$RESPONSE_BODY"; then
  fail "Redeemed invitation code remained visible as pending."
fi

http_request "${TEST_ID}-replay-invitation" \
  --request POST \
  --header "Origin: $BASE_URL" \
  --header 'Content-Type: application/json' \
  --data "{\"email\":\"$INVITED_EMAIL\",\"password\":\"$MEMBER_PASSWORD\",\"code\":\"$INVITATION_CODE\"}" \
  "$BASE_URL/api/organizations/join"
assert_status 400 "$HTTP_STATUS" "Replay of a redeemed invitation"
assert_body_contains "$RESPONSE_BODY" '"code":"invalid-invitation"'

pass "Member listing, email-bound invitation, successful join, role visibility, and single-use redemption"