# Relay Bejanjang Lok

Penerus posisi pemain. API SambasKu hanya memberi tiket. Relay ini jalan di VPS lewat Docker.

Batas yang sudah disepakati: 50 pemain, tiap pemain melihat 10 orang terdekat.

Init ini baru membuka `GET /health`. Protokol kota menyusul.

```bash
bun test
bun start
curl -s http://127.0.0.1:8787/health
```
