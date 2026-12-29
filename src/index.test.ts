import { expect, test } from "bun:test";

test("health menjawab ok", async () => {
  const proc = Bun.spawn(["bun", "src/index.ts"], {
    env: { ...process.env, PORT: "18787" },
    stdout: "pipe",
    stderr: "pipe",
  });
  try {
    let res: Response | undefined;
    for (let i = 0; i < 20; i++) {
      try {
        res = await fetch("http://127.0.0.1:18787/health");
        break;
      } catch {
        await Bun.sleep(50);
      }
    }
    expect(res?.status).toBe(200);
    expect(await res?.json()).toEqual({ ok: true, service: "bejanjang-relay" });
  } finally {
    proc.kill();
    await proc.exited;
  }
});
