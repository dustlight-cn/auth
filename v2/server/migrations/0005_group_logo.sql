-- groups can carry a logo like users and applications do
ALTER TABLE groups ADD COLUMN IF NOT EXISTS logo_key TEXT;
