const port = Number(process.env.PORT ?? 8787);

const server = Bun.serve({
  port,
  fetch(req) {
    const url = new URL(req.url);
    if (url.pathname === "/health") {
      return Response.json({ ok: true, service: "bejanjang-relay" });
    }
    return new Response("Tidak ditemukan", { status: 404 });
  },
});

console.log(JSON.stringify({ msg: "relay siap", port: server.port }));
