ALTER TABLE characters
    -- 환생하며 고른 은혜의 횟수: [무기 칸, 이동 속도, 무기 번호 순서의 재사용 9개, 무기 번호 순서의 공격력 9개].
    -- 모두 더하면 환생한 횟수다.
    ADD COLUMN boons jsonb NOT NULL DEFAULT '[0,0,[0,0,0,0,0,0,0,0,0],[0,0,0,0,0,0,0,0,0]]'
        CHECK (jsonb_typeof(boons) = 'array');
-- 기본값은 있던 줄을 채우는 데만 썼다. 새 줄은 서버가 모두 적는다.
ALTER TABLE characters ALTER COLUMN boons DROP DEFAULT;

-- 이번 구간에 싸운 무기를 여럿 적는다. 무기 번호(1~9) 대신 1 << (번호 - 1)을 더한 수이고, 511은 깨진 것이다.
ALTER TABLE characters DROP CONSTRAINT characters_focus_band_check;
UPDATE characters
SET focus_band = CASE WHEN focus_band = 255 THEN 511
                      WHEN focus_band BETWEEN 1 AND 9 THEN 1 << (focus_band - 1)
                      ELSE 0 END
WHERE focus_band <> 0;
ALTER TABLE characters ADD CONSTRAINT characters_focus_band_check CHECK (focus_band BETWEEN 0 AND 511);
