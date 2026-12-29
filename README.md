<p align="center">
  <img src="assets/logo/sambasku-v2.svg" alt="SambasKu" width="160" />
</p>

# Relay SambasKu

Layanan kecil yang menjaga pemain tetap saling melihat saat main bersama di SambasKu. Ditulis dengan Rust, jalan di VPS lewat Docker.

API SambasKu hanya mengeluarkan tiket masuk. Relay yang meneruskan kehadiran pemain. Posisi tidak disimpan ke database.

Saat ini dipakai satu permainan. Nanti bisa dipakai permainan lain tanpa ganti nama layanan.

## Alamat

| Flavor | Relay | API |
| --- | --- | --- |
| Staging | `wss://relay-sambasku.iamutaki.com` | `https://sambasku-staging.iamutaki.com` |
| Produksi | `wss://relay.sambasku.com` | `https://api.sambasku.com` |

Aplikasi membaca alamat itu sesuai flavor. Argumen kosong = main sendiri, tanpa jaringan.

DNS relay: record `A` DNS only ke VPS. TLS di Nginx Proxy Manager. Port Docker hanya di `127.0.0.1`.

## Kunci

Relay hanya memverifikasi tiket. Kunci privat tetap di API.

Isi `.env` host dari `JWT_PUBLIC_KEY` API flavor yang sama. Jangan taruh kunci itu di repo.

```bash
# lokal
./scripts/write-ticket-env.sh ../api/.env

# di VPS, pakai .env API yang sedang menandatangani tiket
./scripts/write-ticket-env.sh ~/docker/sambasku-api/.env ~/docker/sambasku-relay/.env
```

Contoh kosong ada di `.env.example`.

## Jalan lokal

```bash
cargo test
cargo run
curl -s http://127.0.0.1:8787/health
```

## Rilis image

Satu image: `ghcr.io/sambasku/relay`.

| Pemicu | Image |
| --- | --- |
| Push branch `staging` | `:staging` setelah tes |
| Tag `v0.1.2` | `:v0.1.2` + `:production` |

```bash
git checkout staging
git push origin staging

git tag v0.1.2
git push origin v0.1.2
```

Compose default memakai `:staging`. Produksi pin `:production` atau `:v0.1.2`. Package GHCR di-set Public sekali supaya pull tanpa PAT.
