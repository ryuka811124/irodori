FROM node:24-slim AS web
WORKDIR /web
COPY web/package.json web/package-lock.json ./
RUN npm ci --no-audit --no-fund
COPY web .
RUN npm run build

FROM rust:1-slim-trixie AS server
RUN apt-get update && apt-get install -y --no-install-recommends gcc libc6-dev make perl cmake
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY crates crates
COPY --from=web /web/dist web/dist
COPY --from=web /web/dist-screen web/dist-screen
RUN cargo build --release --locked -p irodori-server -p irodori-agent -p irodori-fleet

FROM debian:trixie-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates ffmpeg && rm -rf /var/lib/apt/lists/* && useradd --system --uid 1000 irodori && mkdir /data && chown irodori /data
COPY --from=server /src/target/release/irodori-server /src/target/release/irodori-agent /src/target/release/irodori-fleet /usr/local/bin/
COPY demo/media /demo
USER irodori
ENV IRODORI_DATA=/data IRODORI_ADDRESS=0.0.0.0:8036
VOLUME /data
EXPOSE 8036
CMD ["irodori-server"]
