# Runtime relay Bejanjang Lok. Versi dikunci, jangan latest.
FROM rust:1.101.0-alpine AS build
WORKDIR /src
RUN apk add --no-cache musl-dev
COPY Cargo.toml Cargo.lock ./
COPY src ./src
RUN cargo build --release

FROM alpine:3.21
RUN adduser -D -H relay
COPY --from=build /src/target/release/bejanjang-relay /usr/local/bin/bejanjang-relay
USER relay
ENV PORT=8787
EXPOSE 8787
CMD ["bejanjang-relay"]
