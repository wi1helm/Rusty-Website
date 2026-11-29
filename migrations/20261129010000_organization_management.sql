ALTER TABLE organization_members
    DROP CONSTRAINT organization_members_role_check;

ALTER TABLE organization_members
    ADD CONSTRAINT organization_members_role_check
        CHECK (role IN ('owner', 'admin', 'recruiter', 'member'));

ALTER TABLE organization_profiles
    ALTER COLUMN updated_by_member_id DROP NOT NULL;

ALTER TABLE organization_profiles
    DROP CONSTRAINT organization_profiles_updated_by_member_id_fkey;

ALTER TABLE organization_profiles
    ADD CONSTRAINT organization_profiles_updated_by_member_id_fkey
        FOREIGN KEY (updated_by_member_id) REFERENCES organization_members(id) ON DELETE SET NULL;

CREATE TABLE organization_slug_redirects (
    id BIGSERIAL PRIMARY KEY,
    organization_id BIGINT NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    slug TEXT NOT NULL UNIQUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE organization_invitations (
    id BIGSERIAL PRIMARY KEY,
    organization_id BIGINT NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    email TEXT NOT NULL,
    role TEXT NOT NULL CHECK (role IN ('admin', 'recruiter', 'member')),
    token_hash TEXT NOT NULL UNIQUE,
    expires_at TIMESTAMPTZ NOT NULL,
    accepted_at TIMESTAMPTZ,
    revoked_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    created_by_member_id BIGINT REFERENCES organization_members(id) ON DELETE SET NULL
);

CREATE INDEX organization_invitations_pending_by_organization
    ON organization_invitations (organization_id, expires_at)
    WHERE accepted_at IS NULL AND revoked_at IS NULL;

CREATE UNIQUE INDEX organization_invitations_unique_pending_email
    ON organization_invitations (organization_id, lower(email))
    WHERE accepted_at IS NULL AND revoked_at IS NULL;