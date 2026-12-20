# Altitude test sandbox: Ubuntu 24.04 with PostgreSQL 16.
# Used to test database migrations and the backend against a real server.
# Not a production image: production uses database/Dockerfile.
FROM ubuntu:24.04

ENV DEBIAN_FRONTEND=noninteractive
RUN apt-get update \
 && apt-get install -y --no-install-recommends postgresql-16 postgresql-client-16 ca-certificates \
 && rm -rf /var/lib/apt/lists/*

ENV PATH=/usr/lib/postgresql/16/bin:$PATH \
    PGDATA=/var/lib/postgresql/data

COPY entrypoint.sh /usr/local/bin/sandbox-entrypoint
RUN chmod +x /usr/local/bin/sandbox-entrypoint

EXPOSE 5432
USER postgres
ENTRYPOINT ["sandbox-entrypoint"]
