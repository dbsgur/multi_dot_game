#!/usr/bin/env bash
# 백업 파일로 DB를 되돌린다. 게임 서버를 끄고 실행한다.
#
#   DB_NAME=mdg_check scripts/restore.sh backups/mdg-20260101T000000Z.dump   # 다른 이름으로 풀어 보기
#   scripts/restore.sh --overwrite backups/mdg-20260101T000000Z.dump         # 지금 DB를 바꾸기
#
# 표가 하나라도 있는 DB는 --overwrite를 붙여야 바꾼다.
# 임시 DB에 모두 푼 뒤 이름을 바꾸므로, 중간에 실패해도 원래 DB는 그대로다.
set -euo pipefail

DB_NAME=${DB_NAME:-mdg}
DB_USER=${DB_USER:-mdg}

die() {
  echo "복원 실패: $*" >&2
  exit 1
}
overwrite=false
if [[ ${1:-} == --overwrite ]]; then
  overwrite=true
  shift
fi
[[ $# -eq 1 ]] || die "쓰는 법: scripts/restore.sh [--overwrite] <백업 파일>"
[[ $DB_NAME =~ ^[a-z_][a-z0-9_]*$ ]] || die "DB_NAME이 올바르지 않습니다: $DB_NAME"
[[ -r $1 ]] || die "파일을 읽을 수 없습니다: $1"
file=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")

cd "$(dirname "$0")/.."
sql() {
  local database=$1
  shift
  docker compose exec -T --env PGOPTIONS="-c client_min_messages=warning" db psql --username="$DB_USER" --dbname="$database" \
    --no-psqlrc --quiet --tuples-only --no-align --set=ON_ERROR_STOP=1 "$@" </dev/null
}

exists=$(sql postgres -c "SELECT count(*) FROM pg_database WHERE datname = '$DB_NAME'")
if [[ $exists == 1 ]]; then
  tables=$(sql "$DB_NAME" -c "SELECT count(*) FROM pg_tables WHERE schemaname NOT IN ('pg_catalog', 'information_schema')")
  [[ $tables == 0 || $overwrite == true ]] ||
    die "${DB_NAME}에 이미 표가 ${tables}개 있습니다. 지금 내용을 버리려면 --overwrite를 붙이세요"
  users=$(sql postgres -c "SELECT count(*) FROM pg_stat_activity WHERE datname = '$DB_NAME'")
  [[ $users == 0 ]] || die "${DB_NAME}에 연결된 곳이 ${users}군데 있습니다. 게임 서버를 먼저 끄세요"
fi

temporary=${DB_NAME}_restoring
replaced=${DB_NAME}_replaced
trap 'sql postgres -c "DROP DATABASE IF EXISTS $temporary"' EXIT
sql postgres -c "DROP DATABASE IF EXISTS $temporary" -c "CREATE DATABASE $temporary TEMPLATE template0"
docker compose exec -T db pg_restore --username="$DB_USER" --dbname="$temporary" \
  --exit-on-error --no-owner <"$file" || die "파일을 풀지 못했습니다. ${DB_NAME}은 그대로입니다"

if [[ $exists == 1 ]]; then
  sql postgres -c "BEGIN" \
    -c "ALTER DATABASE $DB_NAME RENAME TO $replaced" \
    -c "ALTER DATABASE $temporary RENAME TO $DB_NAME" \
    -c "COMMIT"
  sql postgres -c "DROP DATABASE $replaced"
else
  sql postgres -c "ALTER DATABASE $temporary RENAME TO $DB_NAME"
fi
echo "${DB_NAME}을 ${file}의 내용으로 되돌렸습니다"
