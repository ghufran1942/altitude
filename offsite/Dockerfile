# One image for both ends of the off-site copy: serve.sh (main server) and
# pull.sh (cloud server). rrsync limits the pull key to read-only rsync;
# pg_restore 18 checks the dumps (it reads dumps of PostgreSQL 16).
FROM alpine:3.25
RUN apk add --no-cache rsync rrsync openssh-server openssh-client postgresql18-client tini
COPY serve.sh pull.sh /usr/local/bin/
ENTRYPOINT ["/sbin/tini", "--"]
