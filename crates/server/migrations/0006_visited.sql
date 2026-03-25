-- 가 본 안전지대. zones.json에 나오는 차례대로 비트 하나씩이고, 처음 마을에는 누구나 가 봤다.
ALTER TABLE characters
    ADD COLUMN visited smallint NOT NULL DEFAULT 1 CHECK (visited BETWEEN 1 AND 255);
-- 기본값은 있던 줄을 채우는 데만 썼다. 새 줄은 서버가 모두 적는다.
ALTER TABLE characters ALTER COLUMN visited DROP DEFAULT;
