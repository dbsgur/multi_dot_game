-- 범위는 서버도 지킨다. 여기서 한 번 더 막는 것은 손으로 고치다 잘못 넣은 값이 게임에 들어가지 않게 하려는 것이다.
CREATE TABLE characters (
    id           bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    name         text NOT NULL CHECK (char_length(name) BETWEEN 2 AND 8),
    job          smallint NOT NULL CHECK (job IN (0, 1)),
    level        smallint NOT NULL CHECK (level BETWEEN 1 AND 30),
    exp          bigint NOT NULL CHECK (exp BETWEEN 0 AND 4294967295),
    hp           integer NOT NULL CHECK (hp BETWEEN 0 AND 65535),
    mp           integer NOT NULL CHECK (mp BETWEEN 0 AND 65535),
    -- 아직 한 번도 들어온 적이 없으면 둘 다 NULL.
    x            smallint CHECK (x BETWEEN 0 AND 255),
    y            smallint CHECK (y BETWEEN 0 AND 255),
    dir          smallint NOT NULL CHECK (dir BETWEEN 0 AND 3),
    guest        boolean NOT NULL,
    admin        boolean NOT NULL,
    created_at   timestamptz NOT NULL DEFAULT now(),
    last_seen_at timestamptz NOT NULL DEFAULT now(),
    -- 마지막으로 반영한 저장 요청의 번호. 늦게 도착한 옛 저장이 새 상태를 덮지 못하게 한다.
    save_seq     bigint NOT NULL DEFAULT 0,
    CHECK ((x IS NULL) = (y IS NULL))
);

-- 정렬 규칙을 고정해 두면 DB를 다른 OS나 이미지로 옮겨도 색인이 어긋나지 않는다.
CREATE UNIQUE INDEX characters_name_key ON characters (lower(name) COLLATE "C");

CREATE TABLE tokens (
    -- 토큰의 SHA-256. 원래 값은 어디에도 없다.
    hash         bytea PRIMARY KEY CHECK (octet_length(hash) = 32),
    character_id bigint NOT NULL REFERENCES characters ON DELETE CASCADE
);

CREATE INDEX tokens_character_id_idx ON tokens (character_id);
