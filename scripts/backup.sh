#!/usr/bin/env bash
# DB를 파일 하나로 백업하고 오래된 백업을 지운다. 게임 서버가 켜져 있어도 된다.
#
#   scripts/backup.sh
#   BACKUP_DIR=/var/backups/mdg KEEP=30 scripts/backup.sh
#
# docker compose의 db 컨테이너 안에 있는 pg_dump를 쓰므로 DB와 버전이 늘 같다.
set -euo pipefail

DB_NAME=${DB_NAME:-mdg}
DB_USER=${DB_USER:-mdg}
KEEP=${KEEP:-14}
root=$(cd "$(dirname "$0")/.." && pwd)
BACKUP_DIR=${BACKUP_DIR:-$root/backups}

die() {
  echo "백업 실패: $*" >&2
  exit 1
}
[[ $DB_NAME =~ ^[a-z_][a-z0-9_]*$ ]] || die "DB_NAME이 올바르지 않습니다: $DB_NAME"
[[ $KEEP =~ ^[1-9][0-9]*$ ]] || die "KEEP은 1 이상의 정수여야 합니다: $KEEP"

# 비밀번호와 토큰의 해시, 신고된 채팅이 들어 있으므로 다른 사용자가 읽지 못하게 한다.
umask 077
mkdir -p "$BACKUP_DIR"
BACKUP_DIR=$(cd "$BACKUP_DIR" && pwd)
file=$BACKUP_DIR/$DB_NAME-$(date -u +%Y%m%dT%H%M%SZ).dump
partial=$file.partial
trap 'rm -f "$partial"' EXIT

cd "$root"
docker compose exec -T db pg_dump --username="$DB_USER" --format=custom "$DB_NAME" >"$partial" ||
  die "pg_dump가 끝나지 못했습니다"
# 끝까지 읽어 봐야 중간에 잘린 파일을 알아챌 수 있다.
docker compose exec -T db pg_restore --file=/dev/null <"$partial" ||
  die "만든 파일을 다시 읽을 수 없습니다"
mv "$partial" "$file"
echo "$file ($(wc -c <"$file" | tr -d ' ')바이트)"

# 이름이 시각이라 이름순이 곧 시간순이다.
find "$BACKUP_DIR" -maxdepth 1 -name "$DB_NAME-[0-9]*T[0-9]*Z.dump" | sort -r | tail -n "+$((KEEP + 1))" |
  while IFS= read -r old; do
    rm "$old"
    echo "오래된 백업을 지웠습니다: $old"
  done
