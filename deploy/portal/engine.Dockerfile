FROM rust:1.92-slim AS build

WORKDIR /workspace
COPY . .
RUN cargo build --locked -p kemxtri-portal-engine --release

FROM debian:stable-slim

RUN groupadd --gid 10001 kemxtri && useradd --uid 10001 --gid 10001 --no-create-home kemxtri
COPY --from=build /workspace/target/release/kemxtri-portal-engine /usr/local/bin/kemxtri-portal-engine
USER 10001:10001
ENV ENGINE_HOST=0.0.0.0 ENGINE_PORT=3101
CMD ["kemxtri-portal-engine"]
