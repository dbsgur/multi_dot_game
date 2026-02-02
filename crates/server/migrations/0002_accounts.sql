-- 직업이 없어지고 손에 든 무기가 역할을 정한다. 이미 있던 캐릭터는 하던 것과 가장 가까운 무기를 든다.

ALTER TABLE characters
    ADD COLUMN gold         bigint NOT NULL DEFAULT 0 CHECK (gold BETWEEN 0 AND 4294967295),
    ADD COLUMN hp_potion    smallint NOT NULL DEFAULT 5 CHECK (hp_potion BETWEEN 0 AND 255),
    ADD COLUMN mp_potion    smallint NOT NULL DEFAULT 0 CHECK (mp_potion BETWEEN 0 AND 255),
    -- 가진 장비마다 [uid, item, plus, slot].
    ADD COLUMN items        jsonb NOT NULL DEFAULT '[]' CHECK (jsonb_typeof(items) = 'array'),
    ADD COLUMN next_uid     bigint NOT NULL DEFAULT 1 CHECK (next_uid BETWEEN 0 AND 4294967295),
    -- 무기 번호 순서로 쌓인 전념 9개.
    ADD COLUMN focus        jsonb NOT NULL DEFAULT '[0,0,0,0,0,0,0,0,0]' CHECK (jsonb_typeof(focus) = 'array'),
    ADD COLUMN focus_band   smallint NOT NULL DEFAULT 0 CHECK (focus_band BETWEEN 0 AND 255),
    -- 차단한 사람의 이름.
    ADD COLUMN blocked      jsonb NOT NULL DEFAULT '[]' CHECK (jsonb_typeof(blocked) = 'array'),
    -- 이때까지 접속하거나 말하지 못한다. 지난 시각이면 풀린 것이다.
    ADD COLUMN banned_until timestamptz,
    ADD COLUMN ban_reason   text NOT NULL DEFAULT '',
    ADD COLUMN muted_until  timestamptz,
    ADD COLUMN mute_reason  text NOT NULL DEFAULT '';

-- 0은 1단계 카타나(7번), 1은 1단계 지팡이(31번).
UPDATE characters
SET items = jsonb_build_array(jsonb_build_array(1, CASE job WHEN 0 THEN 7 ELSE 31 END, 0, 1)),
    next_uid = 2;

ALTER TABLE characters DROP COLUMN job;
-- 기본값은 있던 줄을 채우는 데만 썼다. 새 줄은 서버가 모두 적는다.
ALTER TABLE characters
    ALTER COLUMN gold DROP DEFAULT,
    ALTER COLUMN hp_potion DROP DEFAULT,
    ALTER COLUMN mp_potion DROP DEFAULT,
    ALTER COLUMN items DROP DEFAULT,
    ALTER COLUMN next_uid DROP DEFAULT,
    ALTER COLUMN focus DROP DEFAULT,
    ALTER COLUMN focus_band DROP DEFAULT,
    ALTER COLUMN blocked DROP DEFAULT;

CREATE TABLE accounts (
    id            text COLLATE "C" PRIMARY KEY CHECK (id ~ '^[a-z0-9_]{4,16}$'),
    -- 계정 하나에 캐릭터 하나. 캐릭터가 지워지면 계정도 없다.
    character_id  bigint NOT NULL UNIQUE REFERENCES characters ON DELETE CASCADE,
    -- Argon2id. 매개변수와 소금이 함께 들어 있다.
    password_hash text NOT NULL CHECK (password_hash LIKE '$argon2id$%'),
    created_at    timestamptz NOT NULL DEFAULT now()
);

-- 어느 토큰이 더 나중에 만든 것인지.
ALTER TABLE tokens ADD COLUMN seq bigint GENERATED ALWAYS AS IDENTITY;

-- 캐릭터가 지워져도 신고와 조치는 남는다. 그래서 이름을 함께 적는다.
CREATE TABLE reports (
    id          bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    created_at  timestamptz NOT NULL DEFAULT now(),
    reporter_id bigint REFERENCES characters ON DELETE SET NULL,
    reporter    text NOT NULL,
    target_id   bigint REFERENCES characters ON DELETE SET NULL,
    target      text NOT NULL,
    -- 0 욕설, 1 도배, 2 부정행위, 3 기타.
    reason      smallint NOT NULL CHECK (reason BETWEEN 0 AND 3),
    text        text NOT NULL CHECK (char_length(text) <= 100),
    -- 신고할 때 대상이 마지막으로 한 말. 오래된 것부터.
    lines       text[] NOT NULL,
    closed_at   timestamptz
);

CREATE INDEX reports_reporter_id_idx ON reports (reporter_id, created_at);
CREATE INDEX reports_target_id_idx ON reports (target_id);
CREATE INDEX reports_open_idx ON reports (id) WHERE closed_at IS NULL;

-- 운영자가 한 일. 지우지 않는다.
CREATE TABLE admin_log (
    id         bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    created_at timestamptz NOT NULL DEFAULT now(),
    actor      text NOT NULL,
    action     text NOT NULL,
    -- 누구에게. 모두에게 한 일이면 NULL.
    target     text,
    minutes    integer,
    reason     text NOT NULL
);
