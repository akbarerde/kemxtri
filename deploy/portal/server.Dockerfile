FROM rust:1.92-slim AS build

WORKDIR /workspace
COPY . .
RUN cargo build --locked -p kemxtri-server --release

FROM debian:stable-slim

RUN groupadd --gid 10001 kemxtri && useradd --uid 10001 --gid 10001 --no-create-home kemxtri
COPY --from=build /workspace/target/release/kemxtri-server /usr/local/bin/kemxtri-server
USER 10001:10001
ENV HOST=0.0.0.0 PORT=8080
CMD ["kemxtri-server"]
