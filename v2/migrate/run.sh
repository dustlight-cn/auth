#!/bin/bash
# Move the v1 schema aside, apply the v2 schema and run the data migration.
#
#   DATABASE_URL=postgres://auth:auth@postgres:5432/auth_migrated ./run.sh
#
# The target database must be a copy of the v1 database (createdb -T auth auth_migrated).
set -euo pipefail

: "${DATABASE_URL:?set DATABASE_URL to the target database}"
DIR="$(cd "$(dirname "$0")" && pwd)"
PSQL=(psql "$DATABASE_URL" -v ON_ERROR_STOP=1 -q)

V1_TABLES=(users clients roles authorities user_role client_members client_scope
           client_grant_types client_authority client_resource resources grant_types
           scopes role_authority _sqlx_migrations)

echo "== moving v1 tables into schema v1 =="
"${PSQL[@]}" -c "DROP SCHEMA IF EXISTS v1 CASCADE" -c "CREATE SCHEMA v1"
for table in "${V1_TABLES[@]}"; do
    "${PSQL[@]}" -c "DO \$\$ BEGIN
        IF EXISTS (SELECT 1 FROM information_schema.tables WHERE table_schema='public' AND table_name='$table') THEN
            ALTER TABLE public.$table SET SCHEMA v1;
        END IF;
    END \$\$"
done

echo "== applying the v2 schema =="
"${PSQL[@]}" -f "$DIR/../server/migrations/0001_schema.sql"
"${PSQL[@]}" -f "$DIR/../server/migrations/0002_seed.sql"

echo "== migrating data =="
"${PSQL[@]}" -f "$DIR/0002_migrate_v1.sql"