FROM node:26-slim AS frontend
RUN npm install --global corepack@0.36.0 && corepack enable
WORKDIR /workspace
COPY . .
RUN pnpm install --frozen-lockfile --filter main... --filter organizer... --filter auth... --filter team...
RUN NODE_OPTIONS=--dns-result-order=ipv4first pnpm --workspace-concurrency=1 \
    --filter main --filter organizer --filter auth --filter team build

FROM caddy:2 AS edge
ARG KEMXTRI_RELEASE=local
ENV KEMXTRI_EDGE_RELEASE=${KEMXTRI_RELEASE}
COPY deploy/prod/Caddyfile /etc/caddy/Caddyfile
COPY --from=frontend /workspace/apps/web/auth/dist/client /srv/auth
COPY --from=frontend /workspace/apps/web/team/dist/client /srv/team

FROM rust:1.100.0-bookworm AS backend
WORKDIR /workspace
COPY . .
ARG KEMXTRI_RELEASE=local
RUN KEMXTRI_BUILD_REVISION="$KEMXTRI_RELEASE" cargo build --locked -p kemxtri-core-api -p kemxtri-core-worker --release

FROM debian:bookworm-slim AS runtime
# `pg_dump` 17 for the nightly backup comes from the PostgreSQL project's own
# repository: Debian bookworm ships version 15, which cannot dump a 17 server.
RUN apt-get update \
    && apt-get install --no-install-recommends -y ca-certificates curl gnupg \
    && install -d /usr/share/postgresql-common/pgdg \
    && curl -fsSL -o /usr/share/postgresql-common/pgdg/apt.postgresql.org.asc \
       https://www.postgresql.org/media/keys/ACCC4CF8.asc \
    && echo "deb [signed-by=/usr/share/postgresql-common/pgdg/apt.postgresql.org.asc] https://apt.postgresql.org/pub/repos/apt bookworm-pgdg main" \
       > /etc/apt/sources.list.d/pgdg.list \
    && apt-get update \
    && apt-get install --no-install-recommends -y postgresql-client-17 \
    && apt-get purge -y gnupg && apt-get autoremove -y \
    && rm -rf /var/lib/apt/lists/* \
    && groupadd --gid 1000 kemxtri && useradd --uid 1000 --gid 1000 --no-create-home kemxtri \
    && install -d -o kemxtri -g kemxtri /data \
    && touch /data/.keep && chown kemxtri:kemxtri /data/.keep
USER 1000:1000

FROM runtime AS worker
COPY --from=backend /workspace/target/release/kemxtri-core-worker /usr/local/bin/kemxtri-core-worker
ENTRYPOINT ["kemxtri-core-worker"]

FROM runtime AS api
COPY --from=backend /workspace/target/release/kemxtri-core-api /usr/local/bin/kemxtri-core-api
COPY --from=frontend /workspace/apps/web/main/dist/client /opt/kemxtri/marketplace
COPY --from=frontend /workspace/apps/web/organizer/dist/client /opt/kemxtri/organizer
ENV HOST=0.0.0.0 PORT=8080 DATA_DIR=/data MARKETPLACE_DIR=/opt/kemxtri/marketplace ORGANIZER_DIR=/opt/kemxtri/organizer
EXPOSE 8080
ENTRYPOINT ["kemxtri-core-api"]
