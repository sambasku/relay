<p align="center">
  <img src="assets/logo/sambasku-v2.svg" alt="SambasKu" width="160" />
</p>

# SambasKu Relay

A small service that lets players see each other while playing together in SambasKu. Written in Rust and run on a VPS with Docker.

The SambasKu API only issues an entry ticket. The relay forwards player presence. Positions are not stored in a database.

It currently serves one game. Other games can use the same service later without renaming it.

Each city is its own room: players, chat, and the 50-player limit are never shared between cities. The game sends its city in the first message. Without one, the player enters the first city in the list.

The app reads the relay address from flavor config. Without that address, the game runs offline.

## Keys

The relay only verifies tickets. The private key stays on the API.

Fill the host `.env` from the matching API `JWT_PUBLIC_KEY`. Do not put that key in the repo.

```bash
# local
./scripts/write-ticket-env.sh ../api/.env

# on the VPS, use the API .env that currently signs tickets
./scripts/write-ticket-env.sh ~/docker/sambasku-api/.env ~/docker/sambasku-relay/.env
```

An empty template is in `.env.example`.

## Cities

Set `CITIES` in the host `.env` to a comma-separated list, then restart. The first one is the default. Empty means `sambas`. Unknown cities are rejected.

```bash
CITIES=sambas,singkawang
```

## Local run

```bash
cargo test
cargo run
curl -s http://127.0.0.1:8787/health
```

## Image release

One image: `ghcr.io/sambasku/relay`.

| Trigger | Image |
| --- | --- |
| Push `staging` branch | `:staging` after tests |
| Tag `v0.1.2` | `:v0.1.2` + `:production` |

```bash
git checkout staging
git push origin staging

git tag v0.1.2
git push origin v0.1.2
```

Compose defaults to `:staging`. Production pins `:production` or `:v0.1.2`. Set the GHCR package to Public once so pulls work without a PAT.
