CREATE TABLE admin_users (
    id BIGSERIAL PRIMARY KEY,
    email TEXT NOT NULL,
    username TEXT NOT NULL,
    role TEXT NOT NULL DEFAULT 'admin',
    enabled BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT admin_users_email_key UNIQUE (email),
    CONSTRAINT admin_users_username_key UNIQUE (username),
    CONSTRAINT chk_admin_users_role CHECK (role IN ('viewer', 'operator', 'admin'))
);
