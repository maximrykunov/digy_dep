ALTER TABLE admin_users
    ADD COLUMN password_hash TEXT NOT NULL DEFAULT '';
