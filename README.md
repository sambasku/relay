# Relay SambasKu

Penerus posisi pemain, ditulis dengan Rust. API SambasKu hanya memberi tiket. Relay ini jalan di VPS lewat Docker.

Modul: `city` isi kota, `ticket` verifikasi, `hub` aturan main, `session` soket, `protocol` bentuk pesan, `main` hanya menyalakan.

Batas yang sudah disepakati: 50 pemain, tiap pemain melihat 10 orang terdekat.

Alamat publik:

| Flavor | Relay | API |
| --- | --- | --- |
| Staging | `wss://relay-sambasku.iamutaki.com` | `https://sambasku-staging.iamutaki.com` |
| Produksi | `wss://relay.sambasku.com` | `https://api.sambasku.com` |

SambasKu membaca alamat itu dari `Env` sesuai flavor, lalu mengirimnya ke Godot saat game dibuka. Godot tidak menyimpan daftar host. Argumen kosong = game jalan offline. DNS relay: record `A` DNS only ke VPS, TLS lewat Nginx Proxy Manager.

Protokol: klien membuka `GET /ws`, pesan pertama `{"t":"hello","ticket":"..."}`. Relay menjawab `welcome`, `full`, atau `bad`. Posisi dikirim `{"t":"pose",...}`. Tiap 100 ms relay mengirim `near` berisi paling banyak 10 pemain terdekat. Diam lebih dari 5 detik mengeluarkan pemain. Pemain ke-51 dapat `full` dan tetap main sendiri.

Kunci publik tiket ada di `.env` host (`TICKET_PUBLIC_KEY`), bukan di repo. Relay tidak pegang kunci privat. Isi dari `JWT_PUBLIC_KEY` API flavor yang sama:

```bash
# lokal, API laptop
./scripts/write-ticket-env.sh ../api/.env

# deploy: pakai env API yang menandatangani tiket flavor itu
./scripts/write-ticket-env.sh ../docs/env/env_app/staging-sambasku-api.env .env.staging
./scripts/write-ticket-env.sh ../docs/env/env_app/prod-sambasku-api.env .env.production

# di VPS
./scripts/write-ticket-env.sh ~/docker/sambasku-api/.env ~/docker/sambasku-relay/.env
```

Tiket wajib RS256, audience `sambasku-relay`, dan `jti` sekali pakai. Soket dibatasi 80, pesan 2 KB, pose di luar batas peta dibuang. Port Docker hanya di `127.0.0.1`; TLS di Nginx Proxy Manager.

```bash
cargo test
cargo run
curl -s http://127.0.0.1:8787/health
```

## Rilis image

Satu image: `ghcr.io/sambasku/relay`. Pola sama API: tes dan rilis staging dari branch `staging`; produksi dari tag semver polos.

| Pemicu | Image |
| --- | --- |
| Push branch `staging` | `:staging` + `:sha-…` setelah `cargo test` |
| Tag `v0.1.2` | `:v0.1.2` + `:production` + `:sha-…` |
| Manual Docker GHCR | `:staging` + `:manual` + `:sha-…` |

```bash
# Staging
git checkout staging
git push origin staging

# Produksi
git tag v0.1.2
git push origin v0.1.2
```

Tag `v*-staging` ditolak. Produksi tidak menimpa `:staging`. Compose default memakai `:staging`; VPS produksi pin `:production` atau `:v0.1.2`. Package GHCR di-set Public sekali supaya pull tanpa PAT. `.env` host tetap diisi operator, tidak masuk image.
