# Database migration policy

This directory contains eight SQLx up-migrations. There are currently no paired down-migrations, so `sqlx migrate revert` is not available for these schemas.

Before adding rollback scripts, decide and document a migration policy for development and production. A down script that drops tables or columns can destroy real data; production recovery may be safer through a reviewed forward migration and a database backup/restore procedure. If down-migrations are introduced, document destructive behavior and test each rollback against representative data.
