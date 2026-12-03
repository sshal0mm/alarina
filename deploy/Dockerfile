FROM rust:1-bookworm AS rust
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
COPY tests/vectors ./tests/vectors
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    cargo build --release --locked -p alarina-server -p alarina-cli \
 && mkdir -p /out \
 && cp target/release/alarina-server target/release/alarina-cli /out/

FROM node:22-alpine AS web
WORKDIR /web
RUN corepack enable
COPY web ./
COPY llms.txt ./public/llms.txt
RUN pnpm install --frozen-lockfile \
 && NUXT_PUBLIC_CELO_NETWORK=celo NUXT_PUBLIC_API_BASE="" pnpm build

FROM debian:bookworm-slim AS api
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates \
 && rm -rf /var/lib/apt/lists/* \
 && useradd -r -u 10001 -m alarina \
 && mkdir -p /data && chown 10001:10001 /data
COPY --from=rust /out/alarina-server /out/alarina-cli /usr/local/bin/
USER alarina
WORKDIR /data
EXPOSE 4020
CMD ["alarina-server"]

FROM node:22-alpine AS site
WORKDIR /site
COPY --from=web /web/.output ./.output
USER node
ENV HOST=0.0.0.0 PORT=3000
EXPOSE 3000
CMD ["node", ".output/server/index.mjs"]
