-- 겉모습. 인종, 성별, 머리, 머리 색, 옷, 옷 색이 looks.json의 목록에서 몇 번째인지를 비트로 이어 붙인 것이다
-- (자리는 crates/protocol의 look). 0은 목록마다 첫 번째를 고른 것이다.
ALTER TABLE characters
    ADD COLUMN look integer NOT NULL DEFAULT 0 CHECK (look BETWEEN 0 AND 262143);
-- 기본값은 있던 줄을 채우는 데만 썼다. 새 줄은 서버가 모두 적는다.
ALTER TABLE characters ALTER COLUMN look DROP DEFAULT;
