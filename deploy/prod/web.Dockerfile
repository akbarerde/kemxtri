FROM node:26-slim AS frontend
RUN npm install --global corepack@0.36.0 && corepack enable
WORKDIR /workspace
COPY . .
RUN pnpm install --frozen-lockfile --filter main... --filter organizer...
RUN pnpm --filter main --filter organizer build

FROM rust:1.92-bookworm AS backend
WORKDIR /workspace
COPY . .
RUN cargo build --locked -p kemxtri-server --release

FROM debian:bookworm-slim
RUN apt-get update && apt-get install --no-install-recommends -y ca-certificates curl \
    && rm -rf /var/lib/apt/lists/* \
    && groupadd --gid 1000 kemxtri && useradd --uid 1000 --gid 1000 --no-create-home kemxtri \
    && install -d -o kemxtri -g kemxtri /data \
    && touch /data/.keep && chown kemxtri:kemxtri /data/.keep
COPY --from=backend /workspace/target/release/kemxtri-server /usr/local/bin/kemxtri-server
COPY --from=frontend /workspace/apps/web/main/dist /opt/kemxtri/marketplace
COPY --from=frontend /workspace/apps/web/organizer/dist /opt/kemxtri/organizer
ENV HOST=0.0.0.0 PORT=8080 ORGANIZER_DATA_DIR=/data MARKETPLACE_DIR=/opt/kemxtri/marketplace ORGANIZER_DIR=/opt/kemxtri/organizer
USER 1000:1000
EXPOSE 8080
ENTRYPOINT ["kemxtri-server"]
