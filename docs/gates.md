# 관문 기록

기준을 통과하지 못하면 다음 단계로 넘어가지 않는다. 날짜는 실제로 잰 날이다.

## 관문 1: 봇 1,000개, 1시간 — 통과 (2026-12-28)

기준은 게임 루프의 99%가 30ms 안에 끝나는 것. M3 Pro 맥 한 대에서 서버와 봇을 같이 돌렸다. WebTransport와 WebSocket이 반반, 맵 전체를 걸어 다니며 봇마다 1분에 한 번 채팅한다.

| 항목 | 결과 |
|---|---|
| 접속 유지 | 1,000개 모두, 끊김 0 |
| 게임 루프 1회 | 36,000번 중 99.983%가 30ms 이내, p99 9.7ms |
| 이동 응답 | p50 52ms, p99 102ms, 최대 541ms (약 1,200만 번) |
| 이동 거절, 프로토콜 위반 | 0 |
| 받은 양 | 전체 초당 1.01MB(약 8Mbps), 봇당 1.0KB. 통신 헤더는 뺀 값 |

그 뒤 검토에서 나온 문제를 고치고, 화면 속 위치가 실제와 같은지, 틱이 제때 시작하는지도 판정에 넣어 다시 쟀다. 60초씩이다.

| 행동 | 30ms 이내 | 틱 시작 지연 p99 | 이동 응답 p99 | 위반 |
|---|---|---|---|---|
| walk | 100% | 9.9ms | 104ms | 0 |
| crowd(한곳에 모두 모임) | 99.833% | 9.9ms | 105ms | 0 |

아직 모르는 것: 실제 서버(vCPU 2개, 메모리 2GB)에서의 수치와 실제 인터넷의 지연, 패킷 유실. 공개 전에 그 서버에서 다시 잰다.

### 사냥과 저장을 넣은 뒤 (2026-12-29)

같은 맥에서, 이번에는 PostgreSQL에 저장하면서 쟀다. 모두 봇 1,000개, 두 전송 방식 반반, 위반과 끊김과 이동 거절 0.

| 행동 | 시간 | 틱 p50 / p99 | 틱 시작 지연 p99 | 이동 응답 p99 | 봇당 받은 양 | 저장 평균 / 최대 |
|---|---|---|---|---|---|---|
| hunt, 모두 1레벨로 시작 | 120초 | 1.5 / 4.6ms | 19.3ms | 109ms | 초당 1.27KB | 2.8 / 30ms 이하 |
| hunt, 1~30레벨을 섞음 | 120초 | 1.5 / 4.2ms | 19.4ms | 107ms | 초당 1.21KB | 2.8 / 30ms 이하 |
| crowd(한곳에 모두 모임) | 60초 | 3.2 / 5.0ms | 19.2ms | 108ms | 초당 1.81KB | 3.1 / 20ms 이하 |

- 저장 시간은 저장 한 번(그 틱에 바뀐 몇 명을 한 문장으로)에 걸린 시간이다.
- 1레벨 1,000명이 한꺼번에 시작하면 1레벨에게 맞는 몬스터가 70마리뿐이라 모자란다. 봇 하나가 1분에 0.33마리를 잡았다(레벨을 섞으면 1.37마리).
- 아직 재지 않은 것: 1시간, 실제 서버, 실제 인터넷.

### 무기 9종, 장비, 보스를 넣은 뒤 (2026-12-29)

같은 맥, 같은 방법. 봇은 무기 9종을 고르게 들고, 능력치와 골드, 장비, 상태 효과, 보상이 규칙대로인지도 검사한다. 모두 위반, 끊김, 이동 거절, 저장 실패 0.

| 행동 | 시간 | 틱 p50 / p99 | 틱 시작 지연 p99 | 이동 응답 p99 | 봇당 받은 양 | 저장 평균 / 최대 |
|---|---|---|---|---|---|---|
| hunt, 모두 1레벨로 시작 | 60초 | 1.5 / 4.5ms | 19.5ms | 108ms | 초당 1.50KB | 2.9 / 30ms 이하 |
| hunt, 1~30레벨을 섞음 | 120초 | 1.5 / 2.0ms | 19.4ms | 110ms | 초당 1.26KB | 2.9 / 20ms 이하 |
| town(사고팔기, 강화, 갈아입기, 채팅, 차단) | 60초 | 3.4 / 5.0ms | 19.5ms | 110ms | 초당 2.16KB | 2.9 / 20ms 이하 |
| crowd(한곳에 모두 모임) | 60초 | 3.4 / 5.0ms | 19.4ms | 110ms | 초당 1.78KB | 2.9 / 20ms 이하 |
| boss, 1~30레벨이 모두 보스를 때림 | 60초 | 3.6 / 8.8ms | 19.5ms | 116ms | 초당 14.01KB | 2.7 / 10ms 이하 |
| boss, 25~30레벨이 쓰러뜨려 1,000명이 보상받음 | 170초 | 3.5 / 6.6ms | 19.5ms | 111ms | 초당 10.42KB | 2.9 / 30ms 이하 |

- 1,000명이 보스 하나를 때리는 동안 서버가 보내는 양은 초당 14~16MB(약 130Mbps)로 평소의 열 배다. 실제 서버를 고를 때 회선이 이만큼 되는지 본다.

### 다시 재는 법

개발용 DB가 봇 캐릭터로 차지 않게 DB를 따로 만들고, 끝나면 지운다.

```
docker compose exec db createdb -U mdg mdg_load
DATABASE_URL=postgres://mdg:mdg@127.0.0.1:5433/mdg_load ADMIN_TOKEN=local MAX_CONNECTIONS_PER_IP=5000 \
  GUESTS_PER_IP_HOUR=1000000 GUESTS_PER_IP_DAY=1000000 cargo run --release -p server
ADMIN_TOKEN=local cargo run --release -p loadbot -- --count 1000 --duration 3600 --behavior hunt --chat-rate 1 --report report.json
docker compose exec db dropdb -U mdg mdg_load
```

`--behavior`는 `walk`, `crowd`, `hunt`, `town`, `boss`. `boss`는 서버를 `BOSS_FIRST_SECONDS=20`으로 띄워야 바로 보스가 나온다. 봇이 마을에서 제단까지 걸어가는 데 50초쯤 걸리므로 2분 넘게 잰다(위 표는 제단 곁에서 시작시켰다).

레벨과 장비, 골드를 섞으려면 접속시키기 전에 DB에 이렇게 해 둔다. `town`은 골드가 있어야 사고팔므로 꼭 한다.

```sql
CREATE FUNCTION mix() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE
  kind int := ((NEW.items -> 0 ->> 1)::int - 1) / 6;
  tier int;
BEGIN
  NEW.level := 1 + floor(random() * 30);
  tier := (NEW.level - 1) / 10;
  NEW.items := jsonb_build_array(
    jsonb_build_array(1, kind * 6 + 1 + tier * 2, 0, 1),
    jsonb_build_array(2, 55 + tier * 2, 0, 3));
  NEW.next_uid := 3;
  NEW.focus := jsonb_set(NEW.focus, ARRAY[kind::text], to_jsonb(NEW.level / 10));
  NEW.gold := floor(random() * 3000);
  NEW.hp := 65535;
  NEW.mp := 65535;
  RETURN NEW;
END $$;
CREATE TRIGGER mix BEFORE INSERT ON characters FOR EACH ROW EXECUTE FUNCTION mix();
```

## 관문 2: 지인 20명, 1시간

아직 하지 않았다. 기준은 20명이 한 시간 동시에 플레이하고 절반 이상이 다음 날 다시 접속하는 것.

이때 함께 잴 것: 25~29레벨 캐릭터로 같은 고급 사냥터에서 10분씩, 분당 경험치를 적는다. (1) 카타나 혼자 (2) 카타나와 염주 (3) 카타나 둘 (4) 카타나 둘이 예비 오브로 서로 버프. (2)와 (3)의 한 사람 몫이 (1)보다 적으면 `monsters.json`의 `share.together`를 올리고, (4)가 (3)보다 눈에 띄게 많으면 `share.help_min`을 내린다. 처음 10분은 1레벨 두 사람이 같은 몬스터를 때릴 때도 한 번 잰다.
