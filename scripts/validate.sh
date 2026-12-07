#!/usr/bin/env bash
# Runs the full required workflow against a running API with curl + jq.
# Usage: ./scripts/validate.sh            (API_URL defaults to http://localhost:8080)
set -euo pipefail

API="${API_URL:-http://localhost:8080}"
ADMIN_EMAIL="admin@example.com";     ADMIN_PASSWORD="${SEED_ADMIN_PASSWORD:-Admin@123}"
BOND_EMAIL="jamesbond@example.com";  BOND_PASSWORD="${SEED_STAFF_PASSWORD:-Bond@007}"

for tool in curl jq; do
  command -v "$tool" >/dev/null || { echo "Please install $tool"; exit 1; }
done

step() { printf '\n\033[1m== %s\033[0m\n' "$*" >&2; }
fail() { printf '\033[31mFAIL: %s\033[0m\n' "$*" >&2; exit 1; }
post() { curl -sS -X POST "$API$1" -H 'Content-Type: application/json' "${@:2}"; }

# login_with_2fa EMAIL PASSWORD → prints the JWT
login_with_2fa() {
  local email=$1 password=$2 login challenge code token
  login=$(post /auth/login -d "{\"email\":\"$email\",\"password\":\"$password\"}")
  echo "$login" | jq . >&2
  [ "$(echo "$login" | jq -r '.access_token // empty')" = "" ] || fail "login returned a JWT"
  challenge=$(echo "$login" | jq -r '.login_challenge_id')
  [ "$challenge" != "null" ] || fail "no login_challenge_id"

  code=$(curl -sS "$API/dev/email-logs/latest?email=$email" | jq -r '.code')
  echo "verification code from dev email log: $code" >&2

  token=$(post /auth/verify-2fa -d "{\"login_challenge_id\":\"$challenge\",\"code\":\"$code\"}" | jq -r '.access_token')
  [ "$token" != "null" ] || fail "2FA verification failed for $email"
  echo "$token"
}

step "0. Reset dev data (tasks, challenges, email logs, caches)"
post /dev/reset | jq -c .

step "1. Create users: Admin and James Bond"
post /seed/users | jq '.users'

step "2-4. Admin: login → code from dev email log → verify → JWT"
ADMIN_TOKEN=$(login_with_2fa "$ADMIN_EMAIL" "$ADMIN_PASSWORD")
echo "Admin JWT: ${ADMIN_TOKEN:0:25}..." >&2

step "5. Admin creates exactly 5 tasks"
TASK_IDS=()
i=0
for priority in high medium low medium low; do
  i=$((i + 1))
  id=$(post /tasks -H "Authorization: Bearer $ADMIN_TOKEN" \
        -d "{\"title\":\"Mission $i\",\"description\":\"Task number $i\",\"priority\":\"$priority\"}" | jq -r '.id')
  [ "$id" != "null" ] || fail "could not create task $i"
  echo "created task $i ($priority): $id" >&2
  TASK_IDS+=("$id")
done

step "6. Admin assigns exactly 3 tasks to James Bond"
ASSIGN_IDS=$(printf '"%s",' "${TASK_IDS[@]:0:3}"); ASSIGN_IDS="[${ASSIGN_IDS%,}]"
post /tasks/assign -H "Authorization: Bearer $ADMIN_TOKEN" \
  -d "{\"task_ids\":$ASSIGN_IDS,\"assignee_email\":\"$BOND_EMAIL\"}" | jq '{assigned_to, count}'

step "7-8. James Bond: login → code → verify → JWT"
BOND_TOKEN=$(login_with_2fa "$BOND_EMAIL" "$BOND_PASSWORD")
echo "James Bond JWT: ${BOND_TOKEN:0:25}..." >&2

step "9. James Bond tries to create a task (expect 403)"
STATUS=$(curl -sS -o /tmp/bond_create.json -w '%{http_code}' -X POST "$API/tasks" \
  -H "Authorization: Bearer $BOND_TOKEN" -H 'Content-Type: application/json' \
  -d '{"title":"Licence to create","priority":"high"}')
jq . /tmp/bond_create.json
[ "$STATUS" = "403" ] || fail "expected 403, got $STATUS"
echo "OK: got 403 Forbidden" >&2

step "10. GET /tasks/view-my-tasks as James Bond (expect 3 tasks, cache.hit=false)"
FIRST=$(curl -sS "$API/tasks/view-my-tasks" -H "Authorization: Bearer $BOND_TOKEN")
echo "$FIRST" | jq .
[ "$(echo "$FIRST" | jq '.tasks | length')" = "3" ] || fail "expected 3 tasks"
[ "$(echo "$FIRST" | jq '.cache.hit')" = "false" ] || fail "expected cache.hit=false on first call"

step "11. Call it again (expect cache.hit=true)"
SECOND=$(curl -sS "$API/tasks/view-my-tasks" -H "Authorization: Bearer $BOND_TOKEN")
echo "$SECOND" | jq .
[ "$(echo "$SECOND" | jq '.cache.hit')" = "true" ] || fail "expected cache.hit=true on second call"

printf '\n\033[32mAll workflow steps passed.\033[0m\n'
echo "James Bond token (paste into Postman/curl if needed):"
echo "$BOND_TOKEN"
