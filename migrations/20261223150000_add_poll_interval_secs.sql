-- Интервал опроса нужен форме админки, поэтому выносим его из JSON в колонку.
ALTER TABLE blockchains
    ADD COLUMN poll_interval_secs INTEGER NOT NULL DEFAULT 12;

UPDATE blockchains
SET poll_interval_secs = COALESCE((options ->> 'poll_interval_secs')::integer, poll_interval_secs);

ALTER TABLE blockchains
    ADD CONSTRAINT chk_blockchains_poll_interval_secs CHECK (poll_interval_secs > 0);
