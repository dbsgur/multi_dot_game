-- 환생을 거듭하면 체력이 16비트를 넘는다. 칸은 처음부터 32비트다.
ALTER TABLE characters
    DROP CONSTRAINT characters_hp_check,
    ADD CONSTRAINT characters_hp_check CHECK (hp >= 0);
