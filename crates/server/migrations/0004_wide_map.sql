-- 맵이 네 방향으로 넓어져 왼쪽과 위는 음수가 된다. 있던 자리는 그대로다.
ALTER TABLE characters
    DROP CONSTRAINT characters_x_check,
    DROP CONSTRAINT characters_y_check,
    ADD CONSTRAINT characters_x_check CHECK (x BETWEEN -448 AND 703),
    ADD CONSTRAINT characters_y_check CHECK (y BETWEEN -352 AND 607);
