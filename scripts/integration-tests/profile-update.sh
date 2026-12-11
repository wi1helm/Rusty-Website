#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
source "$SCRIPT_DIR/common.sh"

register_organization profile-update

PROFILE_DISPLAY_NAME="Updated ${TEST_ID}"
PROFILE_ABOUT="Integration profile details ${TEST_ID}"
PROFILE_LINK_LABEL="Integration Website"
PROFILE_LINK_URL="https://example.test/${TEST_ID}"
PROFILE_PAYLOAD="$(python3 -c 'import json,sys; print(json.dumps({"display_name":sys.argv[1],"about":sys.argv[2],"links":[{"label":sys.argv[3],"url":sys.argv[4]}]}))' \
  "$PROFILE_DISPLAY_NAME" "$PROFILE_ABOUT" "$PROFILE_LINK_LABEL" "$PROFILE_LINK_URL")"

http_request "${TEST_ID}-profile-update" \
  --request POST \
  --header "Origin: $BASE_URL" \
  --header 'Content-Type: application/json' \
  --cookie "$COOKIE_JAR" \
  --data "$PROFILE_PAYLOAD" \
  "$BASE_URL/api/profile/update"
assert_status 200 "$HTTP_STATUS" "Profile update"

ROLLBACK_DISPLAY_NAME="Should roll back ${TEST_ID}"
ROLLBACK_PAYLOAD="$(python3 -c 'import json,sys; print(json.dumps({"display_name":sys.argv[1],"about":"This update must roll back","links":[{"label":"Force rollback","url":"https://example.test/rollback"}]}))' "$ROLLBACK_DISPLAY_NAME")"

compose_exec exec -T postgres psql -U "$POSTGRES_USER" -d "$POSTGRES_DB" -v ON_ERROR_STOP=1 <<'SQL'
CREATE FUNCTION reject_test_profile_link() RETURNS trigger AS $$
BEGIN
  IF NEW.label = 'Force rollback' THEN
    RAISE EXCEPTION 'forced profile-link insertion failure';
  END IF;
  RETURN NEW;
END;
$$ LANGUAGE plpgsql;

CREATE TRIGGER reject_test_profile_link
BEFORE INSERT ON organization_profile_links
FOR EACH ROW EXECUTE FUNCTION reject_test_profile_link();
SQL

http_request "${TEST_ID}-profile-update-rollback" \
  --request POST \
  --header "Origin: $BASE_URL" \
  --header 'Content-Type: application/json' \
  --cookie "$COOKIE_JAR" \
  --data "$ROLLBACK_PAYLOAD" \
  "$BASE_URL/api/profile/update"
assert_status 500 "$HTTP_STATUS" "Profile update with forced link-write failure"

persisted_display_name="$(compose_exec exec -T postgres psql -U "$POSTGRES_USER" -d "$POSTGRES_DB" -Atc "SELECT p.display_name FROM organization_profiles p JOIN organizations o ON o.id = p.organization_id WHERE o.slug = '$ORGANIZATION_SLUG'")"
persisted_link_label="$(compose_exec exec -T postgres psql -U "$POSTGRES_USER" -d "$POSTGRES_DB" -Atc "SELECT l.label FROM organization_profile_links l JOIN organizations o ON o.id = l.organization_id WHERE o.slug = '$ORGANIZATION_SLUG' ORDER BY l.position LIMIT 1")"
[[ "$persisted_display_name" == "$PROFILE_DISPLAY_NAME" ]] || fail "Profile fields changed despite the forced link-write failure."
[[ "$persisted_link_label" == "$PROFILE_LINK_LABEL" ]] || fail "Existing links changed despite the forced link-write failure."
pass "Profile fields and links rolled back together after a link-write failure"

compose_exec exec -T postgres psql -U "$POSTGRES_USER" -d "$POSTGRES_DB" -v ON_ERROR_STOP=1 \
  -c 'DROP TRIGGER reject_test_profile_link ON organization_profile_links; DROP FUNCTION reject_test_profile_link();'

http_request "${TEST_ID}-invalid-profile-update" \
  --request POST \
  --header "Origin: $BASE_URL" \
  --header 'Content-Type: application/json' \
  --cookie "$COOKIE_JAR" \
  --data '{"display_name":"<script>","about":"","links":[]}' \
  "$BASE_URL/api/profile/update"
assert_status 400 "$HTTP_STATUS" "Invalid profile update"
assert_body_contains "$RESPONSE_BODY" '"code":"invalid-display-name"'

TOO_MANY_LINKS_PAYLOAD="$(python3 -c 'import json; print(json.dumps({"display_name":"Too many links","about":"","links":[{"label":f"Link {i}","url":f"https://example.test/{i}"} for i in range(11)]}))')"
http_request "${TEST_ID}-too-many-profile-links" \
  --request POST \
  --header "Origin: $BASE_URL" \
  --header 'Content-Type: application/json' \
  --cookie "$COOKIE_JAR" \
  --data "$TOO_MANY_LINKS_PAYLOAD" \
  "$BASE_URL/api/profile/update"
assert_status 400 "$HTTP_STATUS" "Profile update exceeding link limit"
assert_body_contains "$RESPONSE_BODY" '"code":"invalid-link"'

http_request "${TEST_ID}-no-change-profile-update" \
  --request POST \
  --header "Origin: $BASE_URL" \
  --header 'Content-Type: application/json' \
  --cookie "$COOKIE_JAR" \
  --data "$PROFILE_PAYLOAD" \
  "$BASE_URL/api/profile/update"
assert_status 200 "$HTTP_STATUS" "Duplicate profile update"

http_request "${TEST_ID}-updated-public-profile" "$BASE_URL/$ORGANIZATION_SLUG"
assert_status 200 "$HTTP_STATUS" "Updated public profile"
assert_body_contains "$RESPONSE_BODY" "$PROFILE_DISPLAY_NAME"
assert_body_contains "$RESPONSE_BODY" "$PROFILE_ABOUT"
assert_body_contains "$RESPONSE_BODY" "$PROFILE_LINK_LABEL"
assert_body_contains "$RESPONSE_BODY" "$PROFILE_LINK_URL"

pass "Profile update, invalid input, no-change behavior, and public persistence checks"